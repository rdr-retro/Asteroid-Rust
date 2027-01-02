//! Casos reproducibles de la API. Se ejecutan aparte del inventario estático.
//! Solo se carga un DEX sintético de referencias, sin cuerpos de aplicación.
use asteroid_dex::{DexFile, MethodRef, Proto};
use asteroid_vm::{Outcome, Vm};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const PARCEL: &str = "Landroid/os/Parcel;";
const ZONE: &str = "Ljava/util/TimeZone;";
const URI: &str = "Landroid/net/Uri;";

fn references() -> DexFile {
    // Deja que el motor aplique también su registro automático de Android 17.
    let mut dex = DexFile::empty();
    let mut methods = Vec::new();
    let mut protos = Vec::new();
    for (class, name, shorty, param, result) in [
        (PARCEL, "writeByteArray", "VL", vec!["[B"], "V"),
        (
            PARCEL,
            "writeParcelable",
            "VLI",
            vec!["Landroid/os/Parcelable;", "I"],
            "V",
        ),
        (
            PARCEL,
            "readParcelable",
            "LL",
            vec!["Ljava/lang/ClassLoader;"],
            "Landroid/os/Parcelable;",
        ),
        (ZONE, "getOffset", "IJ", vec!["J"], "I"),
        (URI, "getEncodedPath", "L", vec![], "Ljava/lang/String;"),
    ] {
        methods.push(MethodRef {
            class_type: class.into(),
            name: name.into(),
            proto_index: protos.len(),
        });
        protos.push(Proto {
            shorty: shorty.into(),
            return_type: result.into(),
            parameters: param.into_iter().map(String::from).collect(),
        });
    }
    dex.methods = methods.into();
    dex.protos = protos.into();
    dex
}

fn object(out: Outcome) -> Result<u32> {
    match out {
        Outcome::ReturnObject(h) if h != 0 => Ok(h),
        other => Err(format!("se esperaba un objeto, se obtuvo {other:?}").into()),
    }
}

fn parcel(vm: &mut Vm) -> Result<u32> {
    object(vm.call_static_sig(PARCEL, "obtain", "()Landroid/os/Parcel;", &[])?)
}

fn integer(vm: &mut Vm) -> Result<()> {
    let p = parcel(vm)?;
    vm.call_instance(p, "writeInt", "(I)V", &[p, 12345])?;
    vm.call_instance(p, "setDataPosition", "(I)V", &[p, 0])?;
    match vm.call_instance(p, "readInt", "()I", &[p])? {
        Outcome::ReturnInt(12345) => Ok(()),
        o => Err(format!("se esperaba 12345, se obtuvo {o:?}").into()),
    }
}

fn bytes(vm: &mut Vm) -> Result<()> {
    let p = parcel(vm)?;
    let input = vm.alloc_array("[B", 3)?;
    for (i, b) in [5, 0, 42].into_iter().enumerate() {
        vm.array_set_at(input, i, b)?;
    }
    vm.call_instance(p, "writeByteArray", "([B)V", &[p, input])?;
    vm.call_instance(p, "setDataPosition", "(I)V", &[p, 0])?;
    let out = object(vm.call_instance(p, "createByteArray", "()[B", &[p])?)?;
    let len = vm.array_len(out).ok_or("el resultado no es un array")?;
    if len != 3 {
        return Err(format!("se esperaban 3 bytes, se obtuvieron {len}").into());
    }
    for (i, b) in [5, 0, 42].into_iter().enumerate() {
        if vm.array_get_at(out, i)? != b {
            return Err(format!("byte incorrecto en posición {i}").into());
        }
    }
    Ok(())
}

// Un Parcelable nulo se representa mediante una cadena nula. Verificar
// las dos direcciones por separado evita que dos operaciones vacías pasen.
fn write_null(vm: &mut Vm) -> Result<()> {
    let p = parcel(vm)?;
    vm.call_instance(
        p,
        "writeParcelable",
        "(Landroid/os/Parcelable;I)V",
        &[p, 0, 0],
    )?;
    match vm.call_instance(p, "dataPosition", "()I", &[p])? {
        Outcome::ReturnInt(4) => {}
        Outcome::ReturnInt(n) => {
            return Err(format!("se esperaban 4 bytes escritos, se escribieron {n}").into())
        }
        o => return Err(format!("posición inesperada: {o:?}").into()),
    }
    vm.call_instance(p, "setDataPosition", "(I)V", &[p, 0])?;
    match vm.call_instance(p, "readInt", "()I", &[p])? {
        Outcome::ReturnInt(-1) => Ok(()),
        o => Err(format!("se esperaba la marca de nulo (-1), se obtuvo {o:?}").into()),
    }
}

fn read_null(vm: &mut Vm) -> Result<()> {
    let p = parcel(vm)?;
    vm.call_instance(p, "writeString", "(Ljava/lang/String;)V", &[p, 0])?;
    vm.call_instance(p, "setDataPosition", "(I)V", &[p, 0])?;
    let result = vm.call_instance(
        p,
        "readParcelable",
        "(Ljava/lang/ClassLoader;)Landroid/os/Parcelable;",
        &[p, 0],
    )?;
    if !matches!(result, Outcome::ReturnObject(0)) {
        return Err("se esperaba un objeto nulo y se obtuvo un valor distinto".into());
    }
    match vm.call_instance(p, "dataPosition", "()I", &[p])? {
        Outcome::ReturnInt(4) => Ok(()),
        o => Err(format!("se esperaban 4 bytes leídos, se obtuvo {o:?}").into()),
    }
}

fn offset(vm: &mut Vm) -> Result<()> {
    let id = vm.alloc_string("GMT+02:00");
    let z = object(vm.call_static_sig(
        ZONE,
        "getTimeZone",
        "(Ljava/lang/String;)Ljava/util/TimeZone;",
        &[id],
    )?)?;
    match vm.call_instance(z, "getOffset", "(J)I", &[z, 0, 0])? {
        Outcome::ReturnInt(7_200_000) => Ok(()),
        o => Err(format!("se esperaban 7200000 ms, se obtuvo {o:?}").into()),
    }
}

fn path(vm: &mut Vm) -> Result<()> {
    let text = vm.alloc_string("content://local/a%2Fb/c?q=1#fin");
    let u = object(vm.call_static_sig(
        URI,
        "parse",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[text],
    )?)?;
    let h = object(vm.call_instance(u, "getEncodedPath", "()Ljava/lang/String;", &[u])?)?;
    match vm.string_value(h) {
        Some("/a%2Fb/c") => Ok(()),
        v => Err(format!("se esperaba /a%2Fb/c, se obtuvo {v:?}").into()),
    }
}

pub(super) fn check(mut vm: Vm) -> bool {
    vm.load_dex(references());
    let mut ok = true;
    println!("prueba\tresultado\tdetalle");
    for (name, result) in [
        ("Parcel.writeInt + readInt", integer(&mut vm)),
        ("Parcel.writeByteArray + createByteArray", bytes(&mut vm)),
        ("Parcel.writeParcelable(null)", write_null(&mut vm)),
        ("Parcel.readParcelable(null)", read_null(&mut vm)),
        ("TimeZone.getOffset(J)", offset(&mut vm)),
        ("Uri.getEncodedPath", path(&mut vm)),
    ] {
        match result {
            Ok(()) => println!("{name}\tOK\tvalor esperado"),
            Err(e) => {
                ok = false;
                println!("{name}\tFALLO\t{e}");
            }
        }
    }
    ok
}
