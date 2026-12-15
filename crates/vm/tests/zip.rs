use android2_dex::DexFile;
use android2_vm::{Outcome, Vm};

const BIG_DEX: &str = "../../../android-2.0-aosp/cts/tools/dex-tools/dex/classes.dex";
const ZIP_FIXTURE: &[u8] = include_bytes!("zip_fixture.bin");

fn load() -> Vm {
    let data = std::fs::read(BIG_DEX).expect("real classes.dex from the AOSP tree");
    let dex = DexFile::parse(&data).expect("parse classes.dex (handlers included)");
    Vm::new(dex)
}

fn tmp_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("android2rust_{}_{}", std::process::id(), name))
}

fn expect_string(vm: &Vm, outcome: Outcome) -> String {
    match outcome {
        Outcome::ReturnObject(h) => vm.string_value(h).unwrap().to_string(),
        other => panic!("expected object, got {other:?}"),
    }
}

fn open_zip_input(vm: &mut Vm, path: &std::path::Path) -> u32 {
    let path_h = vm.alloc_string(path.to_str().unwrap());
    let fis = vm.alloc_object("Ljava/io/FileInputStream;").unwrap();
    vm.call_instance(fis, "<init>", "(Ljava/lang/String;)V", &[fis, path_h])
        .unwrap();
    let zis = vm.alloc_object("Ljava/util/zip/ZipInputStream;").unwrap();
    vm.call_instance(zis, "<init>", "(Ljava/io/InputStream;)V", &[zis, fis])
        .unwrap();
    zis
}

struct ReadEntry {
    name: String,
    size: i64,
    comp_size: i64,
    crc: i64,
    method: i32,
    is_dir: bool,
    data: Vec<u8>,
}

fn read_all_entries(vm: &mut Vm, zis: u32) -> Vec<ReadEntry> {
    let mut out = Vec::new();
    loop {
        let entry = vm
            .call_instance(zis, "getNextEntry", "()Ljava/util/zip/ZipEntry;", &[zis])
            .unwrap();
        let eh = match entry {
            Outcome::ReturnObject(0) => break,
            Outcome::ReturnObject(h) => h,
            other => panic!("expected entry or null, got {other:?}"),
        };
        let name_out = vm
            .call_instance(eh, "getName", "()Ljava/lang/String;", &[eh])
            .unwrap();
        let name = expect_string(vm, name_out);
        let size = match vm.call_instance(eh, "getSize", "()J", &[eh]).unwrap() {
            Outcome::ReturnWide(v) => v,
            other => panic!("expected wide size, got {other:?}"),
        };
        let crc = match vm.call_instance(eh, "getCrc", "()J", &[eh]).unwrap() {
            Outcome::ReturnWide(v) => v,
            other => panic!("expected wide crc, got {other:?}"),
        };
        let comp_size = match vm
            .call_instance(eh, "getCompressedSize", "()J", &[eh])
            .unwrap()
        {
            Outcome::ReturnWide(v) => v,
            other => panic!("expected wide compressed size, got {other:?}"),
        };
        let method = match vm.call_instance(eh, "getMethod", "()I", &[eh]).unwrap() {
            Outcome::ReturnInt(v) => v,
            other => panic!("expected int method, got {other:?}"),
        };
        let is_dir = vm
            .call_instance(eh, "isDirectory", "()Z", &[eh])
            .unwrap()
            == Outcome::ReturnInt(1);
        let mut data = Vec::new();
        let buf = vm.alloc_array("[B", 8).unwrap();
        loop {
            match vm
                .call_instance(zis, "read", "([B)I", &[zis, buf])
                .unwrap()
            {
                Outcome::ReturnInt(-1) => break,
                Outcome::ReturnInt(n) if n > 0 => {
                    for i in 0..n {
                        data.push(vm.array_get_at(buf, i as usize).unwrap() as u8);
                    }
                }
                other => panic!("unexpected read result {other:?}"),
            }
        }
        vm.call_instance(zis, "closeEntry", "()V", &[zis]).unwrap();
        out.push(ReadEntry {
            name,
            size,
            comp_size,
            crc,
            method,
            is_dir,
            data,
        });
    }
    out
}

#[test]
fn zip_input_reads_fixture_entries() {
    let mut vm = load();
    let path = tmp_path("fixture.zip");
    std::fs::write(&path, ZIP_FIXTURE).unwrap();
    let zis = open_zip_input(&mut vm, &path);
    let entries = read_all_entries(&mut vm, zis);

    assert_eq!(entries.len(), 3);

    assert_eq!(entries[0].name, "stored.txt");
    assert_eq!(entries[0].method, 0);
    assert_eq!(entries[0].size, 13);
    assert_eq!(entries[0].crc, 344332717);
    assert!(!entries[0].is_dir);
    assert_eq!(entries[0].data, b"stored hello\n");

    assert_eq!(entries[1].name, "dir/");
    assert!(entries[1].is_dir);
    assert_eq!(entries[1].size, 0);
    assert_eq!(entries[1].data.len(), 0);

    assert_eq!(entries[2].name, "dir/deflated.txt");
    assert_eq!(entries[2].method, 8);
    assert_eq!(entries[2].size, 360);
    assert_eq!(entries[2].crc, 294859567);
    let expected: Vec<u8> = "deflated content repeated repeated repeated!\n"
        .repeat(8)
        .into_bytes();
    assert_eq!(entries[2].data, expected);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn zip_output_roundtrip_and_crc32() {
    let mut vm = load();

    // CRC32 standard check value for "123456789".
    let crc = vm.alloc_object("Ljava/util/zip/CRC32;").unwrap();
    vm.call_instance(crc, "<init>", "()V", &[crc]).unwrap();
    let digits = vm.alloc_array("[B", 9).unwrap();
    for (i, b) in b"123456789".iter().enumerate() {
        vm.array_set_at(digits, i, *b as u64).unwrap();
    }
    vm.call_instance(crc, "update", "([B)V", &[crc, digits])
        .unwrap();
    assert_eq!(
        vm.call_instance(crc, "getValue", "()J", &[crc]).unwrap(),
        Outcome::ReturnWide(0xCBF4_3926)
    );
    vm.call_instance(crc, "reset", "()V", &[crc]).unwrap();
    assert_eq!(
        vm.call_instance(crc, "getValue", "()J", &[crc]).unwrap(),
        Outcome::ReturnWide(0)
    );

    // Write a stored archive to a host file, then read it back.
    let path = tmp_path("roundtrip.zip");
    let _ = std::fs::remove_file(&path);
    let path_h = vm.alloc_string(path.to_str().unwrap());
    let fos = vm.alloc_object("Ljava/io/FileOutputStream;").unwrap();
    vm.call_instance(fos, "<init>", "(Ljava/lang/String;)V", &[fos, path_h])
        .unwrap();
    let zos = vm.alloc_object("Ljava/util/zip/ZipOutputStream;").unwrap();
    vm.call_instance(zos, "<init>", "(Ljava/io/OutputStream;)V", &[zos, fos])
        .unwrap();

    let make_entry = |vm: &mut Vm, name: &str| -> u32 {
        let e = vm.alloc_object("Ljava/util/zip/ZipEntry;").unwrap();
        let nh = vm.alloc_string(name);
        vm.call_instance(e, "<init>", "(Ljava/lang/String;)V", &[e, nh])
            .unwrap();
        e
    };

    let e1 = make_entry(&mut vm, "a.txt");
    vm.call_instance(zos, "putNextEntry", "(Ljava/util/zip/ZipEntry;)V", &[zos, e1])
        .unwrap();
    let hello = vm.alloc_array("[B", 9).unwrap();
    for (i, b) in b"hello zip".iter().enumerate() {
        vm.array_set_at(hello, i, *b as u64).unwrap();
    }
    vm.call_instance(zos, "write", "([BII)V", &[zos, hello, 0, 9])
        .unwrap();
    vm.call_instance(zos, "closeEntry", "()V", &[zos]).unwrap();

    let e2 = make_entry(&mut vm, "b.bin");
    vm.call_instance(zos, "putNextEntry", "(Ljava/util/zip/ZipEntry;)V", &[zos, e2])
        .unwrap();
    for b in [0u32, 255, 65] {
        vm.call_instance(zos, "write", "(I)V", &[zos, b]).unwrap();
    }
    vm.call_instance(zos, "close", "()V", &[zos]).unwrap();

    let zis = open_zip_input(&mut vm, &path);
    let entries = read_all_entries(&mut vm, zis);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "a.txt");
    assert_eq!(entries[0].data, b"hello zip");
    assert_eq!(entries[0].crc, 2895475595);
    assert_eq!(entries[1].name, "b.bin");
    assert_eq!(entries[1].data, [0u8, 255, 65]);
    assert_eq!(entries[1].crc, 1841190246);

    let _ = std::fs::remove_file(&path);
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc ^ 0xFFFF_FFFF
}

fn write_archive(vm: &mut Vm, path: &std::path::Path, entries: &[(&str, Option<i32>, &[u8])]) {
    let _ = std::fs::remove_file(path);
    let path_h = vm.alloc_string(path.to_str().unwrap());
    let fos = vm.alloc_object("Ljava/io/FileOutputStream;").unwrap();
    vm.call_instance(fos, "<init>", "(Ljava/lang/String;)V", &[fos, path_h])
        .unwrap();
    let zos = vm.alloc_object("Ljava/util/zip/ZipOutputStream;").unwrap();
    vm.call_instance(zos, "<init>", "(Ljava/io/OutputStream;)V", &[zos, fos])
        .unwrap();
    for &(name, method, data) in entries {
        let e = vm.alloc_object("Ljava/util/zip/ZipEntry;").unwrap();
        let nh = vm.alloc_string(name);
        vm.call_instance(e, "<init>", "(Ljava/lang/String;)V", &[e, nh])
            .unwrap();
        if let Some(m) = method {
            vm.call_instance(e, "setMethod", "(I)V", &[e, m as u32])
                .unwrap();
        }
        vm.call_instance(zos, "putNextEntry", "(Ljava/util/zip/ZipEntry;)V", &[zos, e])
            .unwrap();
        if !data.is_empty() {
            let arr = vm.alloc_array("[B", data.len()).unwrap();
            for (i, b) in data.iter().enumerate() {
                vm.array_set_at(arr, i, *b as u64).unwrap();
            }
            vm.call_instance(
                zos,
                "write",
                "([BII)V",
                &[zos, arr, 0, data.len() as u32],
            )
            .unwrap();
        }
        vm.call_instance(zos, "closeEntry", "()V", &[zos]).unwrap();
    }
    vm.call_instance(zos, "close", "()V", &[zos]).unwrap();
}

#[test]
fn zip_deflate_roundtrip_various_payloads() {
    let mut vm = load();

    // Fresh ZipEntry defaults to DEFLATED; setMethod(99) is rejected.
    let e = vm.alloc_object("Ljava/util/zip/ZipEntry;").unwrap();
    let nh = vm.alloc_string("x");
    vm.call_instance(e, "<init>", "(Ljava/lang/String;)V", &[e, nh])
        .unwrap();
    assert_eq!(
        vm.call_instance(e, "getMethod", "()I", &[e]).unwrap(),
        Outcome::ReturnInt(8)
    );
    assert!(vm.call_instance(e, "setMethod", "(I)V", &[e, 99]).is_err());

    let a1000: Vec<u8> = vec![b'a'; 1000];
    let mut lcg_state: u32 = 0x1234_5678;
    let random5000: Vec<u8> = (0..5000)
        .map(|_| {
            lcg_state = lcg_state.wrapping_mul(1103515245).wrapping_add(12345);
            (lcg_state >> 16) as u8
        })
        .collect();
    let repeated: Vec<u8> =
        "the quick brown fox jumps over the lazy dog. ".repeat(40).into_bytes();

    let path = tmp_path("deflated.zip");
    write_archive(
        &mut vm,
        &path,
        &[
            ("empty.txt", Some(8), &[]),
            ("a1000.txt", Some(8), &a1000),
            ("rand.bin", Some(8), &random5000),
            ("rep.txt", Some(8), &repeated),
            ("stored.txt", Some(0), b"stored via setMethod(0)"),
            ("dir/", Some(8), &[]),
        ],
    );

    let zis = open_zip_input(&mut vm, &path);
    let entries = read_all_entries(&mut vm, zis);
    let expected: Vec<(&str, i32, Vec<u8>)> = vec![
        ("empty.txt", 8, Vec::new()),
        ("a1000.txt", 8, a1000.clone()),
        ("rand.bin", 8, random5000.clone()),
        ("rep.txt", 8, repeated.clone()),
        ("stored.txt", 0, b"stored via setMethod(0)".to_vec()),
        ("dir/", 8, Vec::new()),
    ];
    assert_eq!(entries.len(), expected.len());
    for (entry, (name, method, data)) in entries.iter().zip(expected.iter()) {
        assert_eq!(&entry.name, name);
        assert_eq!(entry.method, *method, "method of {name}");
        assert_eq!(entry.size, data.len() as i64, "size of {name}");
        assert_eq!(entry.crc, crc32(data) as i64, "crc of {name}");
        assert_eq!(&entry.data, data, "data of {name}");
    }
    // Real compression happened: heavily compressible payloads shrink.
    assert!(entries[1].comp_size < 100, "a1000 comp={}", entries[1].comp_size);
    assert!(
        entries[3].comp_size < entries[3].size / 4,
        "rep comp={} size={}",
        entries[3].comp_size,
        entries[3].size
    );
    // Stored entry keeps comp_size == size.
    assert_eq!(entries[4].comp_size, entries[4].size);
    assert!(entries[5].is_dir);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn zip_deflated_archive_validated_by_python_zipfile() {
    let mut vm = load();
    let a1000: Vec<u8> = vec![b'a'; 1000];
    let repeated: Vec<u8> = "deflate me deflate me deflate me! ".repeat(60).into_bytes();

    let path = tmp_path("external.zip");
    write_archive(
        &mut vm,
        &path,
        &[
            ("a1000.txt", Some(8), &a1000),
            ("rep.txt", Some(8), &repeated),
            ("stored.txt", Some(0), b"plain stored bytes"),
        ],
    );

    // Independent implementation must parse CRCs and inflate payloads.
    let script = "import sys, zipfile\n\
        z = zipfile.ZipFile(sys.argv[1])\n\
        bad = z.testzip()\n\
        assert bad is None, bad\n\
        infos = {i.filename: i for i in z.infolist()}\n\
        assert infos['a1000.txt'].file_size == 1000\n\
        assert infos['a1000.txt'].compress_type == zipfile.ZIP_DEFLATED\n\
        assert infos['rep.txt'].compress_type == zipfile.ZIP_DEFLATED\n\
        assert infos['stored.txt'].compress_type == zipfile.ZIP_STORED\n\
        assert z.read('a1000.txt') == b'a' * 1000\n\
        assert z.read('stored.txt') == b'plain stored bytes'\n\
        print('PYTHON-ZIP-OK', z.namelist())\n";
    let out = std::process::Command::new("python3")
        .args(["-c", script, path.to_str().unwrap()])
        .output()
        .expect("run python3");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && stdout.contains("PYTHON-ZIP-OK"),
        "python zipfile validation failed: status={} stdout={stdout} stderr={stderr}",
        out.status
    );

    let _ = std::fs::remove_file(&path);
}
