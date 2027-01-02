//! Auditor estático. Cuenta sitios de uso en el bytecode de todos los DEX,
//! no ejecuciones. Una firma registrada no demuestra comportamiento correcto.
#[path = "apk-audit/contratos.rs"]
mod contratos;
#[path = "apk-audit/herencia.rs"]
mod herencia;
use asteroid_apk::Apk;
use asteroid_dex::{
    opcode::{entry_at, DisasmEntry},
    DexFile,
};
use asteroid_vm::{audit::Binding, ApiProfile, Vm};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

const USAGE: &str = "Uso: apk-audit [modo] [--mini sistema] APK...
  --comprobar     Pruebas de API sin APK con el perfil del motor
  --summary       Referencias, perfil y enlaces por APK
  --methods       Detalle de las clases y métodos ausentes
  --prioridades   Firmas para revisar por número de APK y sitios de uso
  --familias      Agrupación por paquete de API, tipo y estado
  --informe       Resumen, prioridades y familias en una sola pasada
El perfil se elige por manifiesto. Se cuentan instrucciones, no ejecuciones.";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
enum Kind {
    Method,
    Static,
    Instance,
}
impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Method => "método",
            Self::Static => "estático",
            Self::Instance => "instancia",
        }
    }
}

#[derive(Hash, Ord, PartialOrd, Eq, PartialEq, Debug)]
struct Member {
    class: String,
    name: String,
    sig: String,
    kind: Kind,
}

#[derive(Default, Clone, Copy)]
struct Sites {
    count: usize,
    interfaces: usize,
}
impl Sites {
    fn add(&mut self, other: Self) {
        self.count += other.count;
        self.interfaces += other.interfaces;
    }
}

struct Uses {
    methods: Vec<Sites>,
    fields: Vec<[usize; 2]>,
    dynamic: usize,
}
impl Uses {
    fn new(d: &DexFile) -> Self {
        Self {
            methods: vec![Sites::default(); d.methods.len()],
            fields: vec![[0, 0]; d.fields.len()],
            dynamic: 0,
        }
    }

    fn scan(&mut self, insns: &[u16]) -> Result<(), String> {
        let mut pc = 0;
        while pc < insns.len() {
            let (entry, w) = entry_at(insns, pc).map_err(|e| format!("pc {pc}: {e:?}"))?;
            pc += w;
            let DisasmEntry::Instruction { decoded: i, .. } = entry else {
                continue;
            };
            match i.opcode {
                0x6e..=0x72 | 0x74..=0x78 => {
                    let s = self
                        .methods
                        .get_mut(i.v_b as usize)
                        .ok_or_else(|| format!("método fuera de rango {}", i.v_b))?;
                    s.count += 1;
                    s.interfaces += usize::from(matches!(i.opcode, 0x72 | 0x78));
                }
                0x52..=0x6d => {
                    // iget/iput son 22c, sget/sput son 21c.
                    let static_field = i.opcode >= 0x60;
                    let idx = if static_field { i.v_b } else { i.v_c };
                    self.fields
                        .get_mut(idx as usize)
                        .ok_or_else(|| format!("campo fuera de rango {idx}"))?
                        [static_field as usize] += 1;
                }
                // invoke-polymorphic e invoke-custom no tienen destino estático ordinario.
                0xfa..=0xfd => self.dynamic += 1,
                _ => {}
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Scan {
    refs: HashMap<Member, Sites>,
    dynamic: usize,
    errors: usize,
    native: usize,
}

impl Scan {
    fn record(&mut self, own: &herencia::Index, member: Member, sites: Sites) {
        match own.external(member) {
            Ok(Some(k)) => self.refs.entry(k).or_default().add(sites),
            Ok(None) => {}
            Err(()) => self.errors += 1,
        }
    }
}

// Pasada previa global: una clase de classes2.dex es interna también para classes.dex.
fn scan(dexes: &[&DexFile], profile: ApiProfile) -> Scan {
    let mut result = Scan::default();
    let mut own = herencia::Index::default();
    for d in dexes {
        for i in 0..d.classes.len() {
            if own.add(profile, d, i).is_err() {
                result.errors += 1;
            }
        }
    }
    for (number, d) in dexes.iter().enumerate() {
        let mut uses = Uses::new(d);
        for idx in 0..d.classes.len() {
            // Evita retener todo el bytecode de los APK grandes.
            let class = match d.peek_class_data(idx, true) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("DEX {} clase {idx}: {e:?}", number + 1);
                    result.errors += 1;
                    continue;
                }
            };
            let Some(data) = class else { continue };
            for method in data.direct_methods.iter().chain(&data.virtual_methods) {
                // ACC_NATIVE declara una dependencia del APK fuera del bytecode.
                if method.access_flags & 0x100 != 0 {
                    result.native += 1;
                }
                if let Some(code) = &method.code {
                    if let Err(e) = uses.scan(&code.insns) {
                        if result.errors < 5 {
                            eprintln!(
                                "DEX {} clase {idx} método {}: {e}",
                                number + 1,
                                method.method_index
                            );
                        }
                        result.errors += 1;
                    }
                }
            }
        }
        result.dynamic += uses.dynamic;
        for (i, s) in uses.methods.into_iter().enumerate() {
            if s.count == 0 {
                continue;
            }
            let Some(m) = d.peek_method(i) else {
                result.errors += 1;
                continue;
            };
            if !own.possible_owner(&m.class_type) {
                continue;
            }
            let Some(p) = d.peek_proto(m.proto_index) else {
                result.errors += 1;
                continue;
            };
            let sig = format!("({}){}", p.parameters.concat(), p.return_type);
            let k = Member {
                class: m.class_type,
                name: m.name,
                sig,
                kind: Kind::Method,
            };
            result.record(&own, k, s);
        }
        for (i, counts) in uses.fields.into_iter().enumerate() {
            for (index, count) in counts.into_iter().enumerate() {
                if count == 0 {
                    continue;
                }
                let Some(f) = d.peek_field(i) else {
                    result.errors += 1;
                    continue;
                };
                let kind = if index == 1 {
                    Kind::Static
                } else {
                    Kind::Instance
                };
                let k = Member {
                    class: f.class_type,
                    name: f.name,
                    sig: f.field_type,
                    kind,
                };
                result.record(
                    &own,
                    k,
                    Sites {
                        count,
                        interfaces: 0,
                    },
                );
            }
        }
    }
    result
}

fn label(b: Binding) -> &'static str {
    use Binding::*;
    match b {
        Registered => "registro",
        SystemDex => "DEX-sistema",
        DefaultValue => "valor-por-defecto",
        AutomaticCandidate => "posible-automático",
        ReceiverRequired => "receptor",
        Abstract => "sin-código",
        SignatureMismatch => "firma-o-constructor",
        MissingClass => "sin-clase",
        MissingMethod => "sin-método",
        MissingField => "campo-no-declarado",
    }
}

#[derive(Default)]
struct Impact {
    apps: BTreeSet<String>,
    sites: usize,
}
impl Impact {
    fn add(&mut self, app: &str, count: usize) {
        self.apps.insert(app.to_owned());
        self.sites += count;
    }
    fn names(&self) -> String {
        self.apps.iter().cloned().collect::<Vec<_>>().join(",")
    }
}
type Findings = BTreeMap<(&'static str, Member), Impact>;

fn priority(findings: &Findings, families: bool) {
    // No mezclar candidatos automáticos, interfaces y ausencias con una puntuación arbitraria.
    let mut groups = BTreeMap::<(&str, &str, &str, &str, &str), Impact>::new();
    for ((state, k), hit) in findings {
        let key = if families {
            let family = k
                .class
                .rsplit_once('/')
                .map_or("(sin paquete)", |(p, _)| p.trim_start_matches('L'));
            (
                *state,
                if k.kind == Kind::Method {
                    "método"
                } else {
                    "campo"
                },
                family,
                "",
                "",
            )
        } else {
            (
                *state,
                k.kind.label(),
                k.class.as_str(),
                k.name.as_str(),
                k.sig.as_str(),
            )
        };
        let row = groups.entry(key).or_default();
        row.apps.extend(hit.apps.iter().cloned());
        row.sites += hit.sites;
    }
    let mut rows: Vec<_> = groups.into_iter().collect();
    rows.sort_unstable_by_key(|(key, v)| (Reverse(v.apps.len()), Reverse(v.sites), *key));
    if families {
        println!("apps\tsitios\testado\ttipo\tpaquete\taplicaciones");
    } else {
        println!("apps\tsitios\testado\ttipo\tclase\tnombre\tfirma\taplicaciones");
    }
    for ((state, kind, class, name, sig), hit) in rows {
        let path = if families {
            class.replace('/', ".")
        } else {
            format!("{class}\t{name}\t{sig}")
        };
        println!(
            "{}\t{}\t{state}\t{kind}\t{path}\t{}",
            hit.apps.len(),
            hit.sites,
            hit.names()
        );
    }
}

fn load(profile: ApiProfile, _art: Option<&Path>, web: bool) -> Vm {
    // Mismo registro inicial que apk-run, sin clases ni datos de usuario.
    // Vm::empty() restringe los opcodes y no sirve para comprobar las API.
    let mut vm = Vm::new(DexFile::empty());
    if web {
        vm.enable_web_layer();
    }
    vm.enable_accounts();
    vm.enable_camera();
    if let Some(dir) = _art {
        asteroid_apk::res::set_mini();
        vm.enable_mini(dir.to_owned());
        asteroid_apk::install::load_mini_system(&mut vm, &dir.join("marco"));
    }
    vm.switch_api_profile(profile);
    vm
}

fn run() -> Result<bool, String> {
    let mut args = std::env::args().skip(1);
    let mut paths = Vec::new();
    let mut mode = String::new();
    let mut art: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(true);
            }
            "--summary" | "--methods" | "--prioridades" | "--familias" | "--informe"
            | "--comprobar"
                if mode.is_empty() =>
            {
                mode = a
            }
            "--mini" if art.is_none() => {
                let p = PathBuf::from(args.next().ok_or("Falta la carpeta de --mini")?);
                for f in ["framework", "core", "twframework"] {
                    let dex = p.join("marco").join(format!("{f}.dex"));
                    let bytes =
                        std::fs::read(&dex).map_err(|e| format!("{}: {e}", dex.display()))?;
                    DexFile::open(std::sync::Arc::new(bytes))
                        .map_err(|e| format!("{}: {e:?}", dex.display()))?;
                }
                art = Some(p);
            }
            "--" => {
                paths.extend(args.map(PathBuf::from));
                break;
            }
            _ if a.starts_with('-') => {
                return Err(format!("Opción incorrecta o incompatible: {a}"))
            }
            _ => paths.push(PathBuf::from(a)),
        }
    }
    if mode == "--comprobar" {
        if !paths.is_empty() {
            return Err("--comprobar no acepta APK".to_owned());
        }
        let profile = if art.is_some() {
            ApiProfile::Android2
        } else {
            ApiProfile::Android17
        };
        return Ok(contratos::check(load(profile, art.as_deref(), false)));
    }
    if paths.is_empty() {
        return Err(USAGE.to_owned());
    }
    let ranked = matches!(mode.as_str(), "--prioridades" | "--familias");
    let mut findings = Findings::new();
    let mut profiles = HashMap::new();
    let mut seen = HashSet::new();
    let mut labels = HashSet::new();
    let mut ok = true;
    if !ranked {
        println!("# app\treferencias externas\tsin clase\tsin método\tenlace exacto %\tperfil\tdex\tregistro\tDEX sistema\tvalor por defecto\tposible automático\treceptor\tsin código\tfirma o constructor\tcampos\tcampos por revisar\tinvocaciones dinámicas\terrores\tmétodos nativos del APK");
    }
    let web = paths
        .iter()
        .any(|p| asteroid_apk::install::has_web_engine(p));
    for path in paths {
        if !seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())) {
            continue;
        }
        let apk = match Apk::open_path(&path) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("{}: {e:?}", path.display());
                ok = false;
                continue;
            }
        };
        let mut app = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if app == "base" {
            app = apk.manifest.package.clone();
        }
        app = app.replace(['\t', '\r', '\n', ','], "_");
        if !labels.insert(app.clone()) {
            app = path
                .display()
                .to_string()
                .replace(['\t', '\r', '\n', ','], "_");
            while !labels.insert(app.clone()) {
                app.push('#');
            }
        }
        let profile = ApiProfile::for_app(apk.manifest.min_sdk, apk.manifest.target_sdk);
        let vm = profiles
            .entry(profile.sdk_int())
            .or_insert_with(|| load(profile, art.as_deref(), web));
        if profile == ApiProfile::Android17 {
            asteroid_vm::camera::attach_android17(std::slice::from_ref(&apk.dex), web);
            asteroid_vm::camera::attach_android17(&apk.extra_dexes, web);
        }
        let mut dexes = Vec::new();
        if apk.dex_bytes_len > 0 {
            dexes.push(&apk.dex);
        }
        dexes.extend(apk.extra_dexes.iter());
        let scan = scan(&dexes, profile);
        if scan.errors > 0 {
            eprintln!("{app}: {} errores, análisis parcial", scan.errors);
            ok = false;
        }
        let mut counts = BTreeMap::new();
        let (mut total, mut fields, mut suspect) = (0, 0, 0);
        for (mut k, s) in scan.refs {
            let b = if k.kind == Kind::Method {
                total += 1;
                let b = vm.audit_method(&k.class, &k.name, &k.sig, s.interfaces == s.count);
                *counts.entry(label(b)).or_insert(0usize) += 1;
                b
            } else {
                fields += 1;
                let b = vm.audit_field(&k.class, &k.name, &k.sig, k.kind == Kind::Static);
                if b != Binding::Registered {
                    suspect += 1;
                }
                b
            };
            if mode != "--summary" && !matches!(b, Binding::Registered | Binding::SystemDex) {
                // El prefijo interno solo distingue las capas en la VM.
                if profile == ApiProfile::Android17 {
                    if k.class.starts_with("L~android/") {
                        k.class.remove(1);
                    }
                    if k.sig.contains("L~android/") {
                        k.sig = k.sig.replace("L~android/", "Landroid/");
                    }
                }
                findings
                    .entry((label(b), k))
                    .or_default()
                    .add(&app, s.count);
            }
        }
        if !ranked {
            use Binding::*;
            let n = |b| counts.get(label(b)).copied().unwrap_or(0);
            let pct = if total == 0 {
                "N/D".into()
            } else {
                format!(
                    "{:.1}",
                    100. * (n(Registered) + n(SystemDex)) as f64 / total as f64
                )
            };
            println!(
                "{app}\t{total}\t{}\t{}\t{pct}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{fields}\t{suspect}\t{}\t{}\t{}",
                n(MissingClass), n(MissingMethod), profile.label(), dexes.len(),
                n(Registered), n(SystemDex), n(DefaultValue), n(AutomaticCandidate),
                n(ReceiverRequired), n(Abstract), n(SignatureMismatch),
                scan.dynamic, scan.errors, scan.native
            );
        }
    }
    if mode == "--informe" {
        priority(&findings, false);
        priority(&findings, true);
    } else if ranked {
        priority(&findings, mode == "--familias");
    } else if mode != "--summary" {
        let mut absent = BTreeMap::<&str, (Impact, BTreeSet<String>)>::new();
        for ((state, k), hit) in &findings {
            if *state != label(Binding::MissingClass) || k.kind != Kind::Method {
                continue;
            }
            let (apps, methods) = absent.entry(&k.class).or_default();
            apps.apps.extend(hit.apps.iter().cloned());
            methods.insert(format!("{}{}", k.name, k.sig));
        }
        println!("\n# clase ausente\tapps\tmétodos referenciados\tlista de apps");
        let mut rows: Vec<_> = absent.into_iter().collect();
        rows.sort_by_key(|(c, (a, m))| (Reverse(a.apps.len()), Reverse(m.len()), *c));
        for (c, (apps, methods)) in rows {
            println!(
                "{c}\t{}\t{}\t{}",
                apps.apps.len(),
                methods.len(),
                apps.names()
            );
            if mode == "--methods" {
                for m in methods {
                    println!("\t{m}");
                }
            }
        }
        println!("\n# clase\tmétodo\tfirma\tapps\tlista de apps");
        let mut rows: Vec<_> = findings
            .iter()
            .filter(|((state, _), _)| *state == label(Binding::MissingMethod))
            .collect();
        rows.sort_by_key(|(_, a)| (Reverse(a.apps.len()), Reverse(a.sites)));
        for ((_, k), a) in rows {
            println!(
                "{}\t{}\t{}\t{}\t{}",
                k.class,
                k.name,
                k.sig,
                a.apps.len(),
                a.names()
            );
        }
    }
    Ok(ok)
}

fn main() {
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asteroid_dex::{ClassData, ClassDef, CodeItem, EncodedMethod, MethodRef, Proto};

    fn fixture(owner: &str) -> DexFile {
        let mut d = DexFile::empty();
        d.protos = vec![Proto {
            shorty: "V".into(),
            return_type: "V".into(),
            parameters: vec![],
        }]
        .into();
        d.methods = [owner, "LInternal;", "LExternal;", "LUnused;"]
            .iter()
            .map(|name| MethodRef {
                class_type: name.to_string(),
                name: "m".into(),
                proto_index: 0,
            })
            .collect::<Vec<_>>()
            .into();
        let method = EncodedMethod {
            method_index: 0,
            access_flags: 8,
            code: Some(CodeItem {
                registers_size: 1,
                ins_size: 0,
                outs_size: 1,
                tries_size: 0,
                debug_info_off: 0,
                insns: vec![0x71, 1, 0, 0x1072, 2, 0, 0x0178, 2, 0, 0xe],
                tries: vec![],
                handlers: vec![],
                line_table: vec![],
                debug_file: None,
            }),
        };
        d.classes = vec![ClassDef {
            class_descriptor: owner.into(),
            access_flags: 1,
            superclass: None,
            interfaces: vec![],
            source_file: None,
            annotations_off: 0,
            static_values_off: 0,
            static_values: vec![],
            class_data: Some(ClassData {
                direct_methods: vec![
                    method,
                    EncodedMethod {
                        method_index: 3,
                        access_flags: 0x108,
                        code: None,
                    },
                ],
                ..Default::default()
            }),
        }]
        .into();
        d
    }

    #[test]
    fn multidex_unifica_clases_y_cuenta_usos_no_firmas_sueltas() {
        let s = scan(
            &[&fixture("LApp;"), &fixture("LInternal;")],
            ApiProfile::Android2,
        );
        assert_eq!((s.errors, s.refs.len(), s.native), (0, 1, 2));
        let (member, sites) = s.refs.iter().next().unwrap();
        assert_eq!(member.class, "LExternal;");
        assert_eq!((sites.count, sites.interfaces), (4, 4));
    }

    #[test]
    fn herencia_excluye_las_declaraciones_propias_y_de_interfaces_del_apk() {
        let mut d = fixture("LHome;");
        let mut home = d.classes[0].clone();
        home.superclass = Some("Landroid/app/Activity;".into());
        home.interfaces.push("LMyInterface;".into());
        d.classes = vec![home].into();
        let interface = fixture("LMyInterface;");
        let mut index = herencia::Index::default();
        for dex in [&d, &interface] {
            index.add(ApiProfile::Android17, dex, 0).unwrap();
        }
        let member = |name: &str| Member {
            class: "LHome;".into(),
            name: name.into(),
            sig: "()V".into(),
            kind: Kind::Method,
        };
        assert_eq!(
            index.external(member("finish")).unwrap().unwrap().class,
            "Landroid/app/Activity;"
        );
        assert!(index.external(member("m")).unwrap().is_none());
        assert!(index.external(member("<init>")).unwrap().is_none());
        let mut no_override = fixture("LHome;");
        let mut c = d.classes[0].clone();
        c.class_data = None;
        no_override.classes = vec![c].into();
        let mut index = herencia::Index::default();
        for dex in [&no_override, &interface] {
            index.add(ApiProfile::Android17, dex, 0).unwrap();
        }
        assert!(index.external(member("m")).unwrap().is_none());
    }

    #[test]
    fn una_clase_inexistente_no_se_interpreta_como_vacia() {
        let d = fixture("LApp;");
        assert!(d.peek_class_data(1, true).is_err());
    }

    #[test]
    fn separa_los_indices_de_instancia_y_estaticos() {
        let mut u = Uses::new(&DexFile::empty());
        u.fields.resize(2, [0, 0]);
        u.scan(&[0x2152, 0, 0x0267, 1, 0x00fc, 0, 0]).unwrap();
        assert_eq!(u.fields, [[1, 0], [0, 1]]);
        assert_eq!(u.dynamic, 1);
    }

    #[test]
    fn no_inventa_llamadas_en_datos_de_switch() {
        let mut u = Uses::new(&DexFile::empty());
        u.scan(&[0x100, 1, 0, 0, 0x71, 0, 0xe]).unwrap();
        assert!(u.scan(&[0x71, 0, 0]).is_err());
        assert!(u.scan(&[0x71]).is_err());
        assert!(u.scan(&[0x100, 1, 0, 0]).is_err());
    }

    #[test]
    fn una_interfaz_no_garantiza_resolucion() {
        let vm = Vm::empty();
        assert_eq!(
            vm.audit_method("Lmissing/I;", "run", "()V", true),
            Binding::MissingClass
        );
        assert_eq!(
            vm.audit_method("Ljava/lang/Object;", "notRegistered", "()V", true),
            Binding::ReceiverRequired
        );
        assert_eq!(
            vm.audit_method("Ljava/lang/Object;", "notRegistered", "()V", false),
            Binding::MissingMethod
        );
        assert_eq!(
            vm.audit_method("Ljava/lang/Object;", "hashCode", "()I", false),
            Binding::Registered
        );
    }

    #[test]
    fn el_perfil_moderno_no_equivale_a_implementacion() {
        let vm = load(ApiProfile::Android17, None, false);
        assert_eq!(
            vm.audit_method("Ljava/util/List;", "size", "()I", true),
            Binding::ReceiverRequired
        );
        assert_eq!(
            vm.audit_method("Landroid/view/View;", "testUnknown", "()V", false),
            Binding::AutomaticCandidate
        );
        assert_eq!(
            vm.audit_method("Ljava/util/List;", "testUnknown", "()V", true),
            Binding::ReceiverRequired
        );
        assert_eq!(
            vm.audit_field("Landroid/view/View;", "testUnknown", "I", false),
            Binding::AutomaticCandidate
        );
        assert!(asteroid_vm::audit::system_type(
            ApiProfile::Android17,
            "Landroid/view/View;"
        ));
        assert!(!asteroid_vm::audit::system_type(
            ApiProfile::Android2,
            "Landroid/view/View;"
        ));
        assert_eq!(
            vm.audit_method("Loutside/Missing;", "testUnknown", "()V", false),
            Binding::MissingClass
        );
    }

    #[test]
    fn agrupa_por_aplicacion_y_suma_sitios() {
        let mut i = Impact::default();
        for app in ["a", "a", "b"] {
            i.add(app, 2);
        }
        assert_eq!((i.apps.len(), i.sites), (2, 6));
    }
}
