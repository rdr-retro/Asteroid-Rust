//! Índice compartido por los DEX de un APK. Una referencia puede nombrar
//! la subclase local aunque el miembro sea de una clase del sistema.
use super::{Kind, Member};
use asteroid_dex::DexFile;
use asteroid_vm::{audit::system_type, ApiProfile};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

struct Local<'a> {
    dex: &'a DexFile,
    index: usize,
    parent: Option<String>,
    declarations: OnceCell<Option<Declarations>>,
}

#[derive(Default)]
struct Declarations {
    interfaces: Vec<String>,
    methods: HashSet<(String, String)>,
    fields: HashSet<(String, String)>,
}

impl Local<'_> {
    fn declarations(&self) -> Option<Declarations> {
        let d = self.dex;
        let mut members = Declarations {
            interfaces: d.peek_class_interfaces(self.index).ok()?,
            ..Default::default()
        };
        if let Some(data) = d.peek_class_data(self.index, false).ok()? {
            for method in data.direct_methods.iter().chain(&data.virtual_methods) {
                let m = d.peek_method(method.method_index)?;
                let p = d.peek_proto(m.proto_index)?;
                members.methods.insert((
                    m.name,
                    format!("({}){}", p.parameters.concat(), p.return_type),
                ));
            }
            for field in data.static_fields.iter().chain(&data.instance_fields) {
                let f = d.peek_field(field.field_index)?;
                members.fields.insert((f.name, f.field_type));
            }
        }
        Some(members)
    }
}

#[derive(Default)]
pub(super) struct Index<'a>(HashMap<String, Local<'a>>);

impl<'a> Index<'a> {
    pub fn add(&mut self, profile: ApiProfile, dex: &'a DexFile, index: usize) -> Result<(), ()> {
        let (name, parent) = dex.peek_class_head(index).ok_or(())?;
        if !system_type(profile, &name) {
            self.0.entry(name).or_insert(Local {
                dex,
                index,
                parent,
                declarations: OnceCell::new(),
            });
        }
        Ok(())
    }

    /// Sigue el mismo criterio conservador que AppClasses::system_ancestor.
    /// No atribuir a Object lo que la app promete por una interfaz.
    fn ancestor<'b>(&'b self, mut class: &'b str) -> Option<&'b str> {
        for _ in 0..40 {
            match self.0.get(class) {
                Some(local) => class = local.parent.as_deref()?,
                None => {
                    return (class.starts_with("Landroid/")
                        || class.starts_with("Ljava/util/concurrent/"))
                    .then_some(class)
                }
            }
        }
        None
    }

    /// Evita leer prototipos cuando no hay ningún ancestro de interés.
    pub fn possible_owner(&self, class: &str) -> bool {
        !class.starts_with('[') && (!self.0.contains_key(class) || self.ancestor(class).is_some())
    }

    /// Devuelve el nombre externo si el miembro no está definido en la
    /// aplicación. Solo materializa las declaraciones de las clases consultadas.
    pub fn external(&self, mut member: Member) -> Result<Option<Member>, ()> {
        if member.class.starts_with('[') {
            return Ok(None);
        }
        let Some(local) = self.0.get(&member.class) else {
            return Ok(Some(member));
        };
        if matches!(member.name.as_str(), "<init>" | "<clinit>") {
            return Ok(None);
        }
        let Some(parent) = local.parent.as_deref() else {
            return Ok(None);
        };
        let Some(ancestor) = self.ancestor(parent) else {
            return Ok(None);
        };
        let key = (member.name, member.sig);
        let mut todo = vec![member.class.as_str()];
        let mut seen = HashSet::new();
        while let Some(c) = todo.pop() {
            if !seen.insert(c) {
                continue;
            }
            let Some(local) = self.0.get(c) else {
                continue;
            };
            let decl = local
                .declarations
                .get_or_init(|| local.declarations())
                .as_ref()
                .ok_or(())?;
            let set = if member.kind == Kind::Method {
                &decl.methods
            } else {
                &decl.fields
            };
            if set.contains(&key) {
                return Ok(None);
            }
            todo.extend(decl.interfaces.iter().map(String::as_str));
            todo.extend(local.parent.as_deref());
        }
        member.class = ancestor.to_owned();
        (member.name, member.sig) = key;
        Ok(Some(member))
    }
}
