// Convierte las apps del Galaxy Mini (APK sin código + .odex) en APK normales.
//   java -cp dexlib2:util:guava Deodex.java <system> <salida> App [App...]
//   java -cp dexlib2:util:guava Deodex.java <system> <salida> --marco
// Usa dexlib2 (viene con Android Studio) para deshacer las instrucciones
// optimizadas de dexopt con el framework del propio teléfono.
import com.android.tools.smali.dexlib2.*;
import com.android.tools.smali.dexlib2.analysis.*;
import com.android.tools.smali.dexlib2.dexbacked.*;
import com.android.tools.smali.dexlib2.iface.*;
import com.android.tools.smali.dexlib2.iface.instruction.*;
import com.android.tools.smali.dexlib2.immutable.*;
import com.android.tools.smali.dexlib2.immutable.instruction.*;
import com.android.tools.smali.dexlib2.writer.io.MemoryDataStore;
import com.android.tools.smali.dexlib2.writer.pool.DexPool;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

public class Deodex {
    static final Opcodes OPS = Opcodes.forApi(8);
    static int dead;

    static DexBackedOdexFile odex(Path p) throws IOException {
        try (InputStream in = new BufferedInputStream(Files.newInputStream(p))) {
            return DexBackedOdexFile.fromInputStream(OPS, in);
        }
    }

    static MethodImplementation fix(ClassPath cp, Method m, InlineMethodResolver inl) {
        MethodImplementation impl = m.getImplementation();
        if (impl == null) return null;
        MethodAnalyzer an = new MethodAnalyzer(cp, m, inl, false);
        if (an.getAnalysisException() != null) throw an.getAnalysisException();
        List<Instruction> out = new ArrayList<>();
        for (Instruction i : an.getInstructions()) {
            if (i instanceof UnresolvedOdexInstruction) {
                // El objeto es siempre null: en el teléfono lanzaría NPE.
                UnresolvedOdexInstruction u = (UnresolvedOdexInstruction) i;
                out.add(new ImmutableInstruction11x(Opcode.THROW, u.objectRegisterNum));
                int units = u.originalInstruction.getCodeUnits();
                for (int k = 1; k < units; k++) out.add(new ImmutableInstruction10x(Opcode.NOP));
                dead++;
            } else {
                if (i.getOpcode().odexOnly()) throw new IllegalStateException("queda " + i.getOpcode() + " en " + m);
                out.add(i);
            }
        }
        return new ImmutableMethodImplementation(impl.getRegisterCount(), out, impl.getTryBlocks(), impl.getDebugItems());
    }

    static byte[] convert(ClassPath cp, DexBackedOdexFile dex) throws IOException {
        InlineMethodResolver inl = InlineMethodResolver.createInlineMethodResolver(dex.getOdexVersion());
        DexPool pool = new DexPool(OPS);
        for (ClassDef c : dex.getClasses()) {
            List<Method> ms = new ArrayList<>();
            for (Method m : c.getMethods()) {
                MethodImplementation impl;
                try { impl = fix(cp, m, inl); }
                catch (RuntimeException e) { throw new RuntimeException(m.toString(), e); }
                ms.add(new ImmutableMethod(m.getDefiningClass(), m.getName(), m.getParameters(), m.getReturnType(),
                    m.getAccessFlags(), m.getAnnotations(), m.getHiddenApiRestrictions(), impl));
            }
            pool.internClass(new ImmutableClassDef(c.getType(), c.getAccessFlags(), c.getSuperclass(), c.getInterfaces(),
                c.getSourceFile(), c.getAnnotations(), c.getFields(), ms));
        }
        MemoryDataStore ds = new MemoryDataStore();
        pool.writeTo(ds);
        return Arrays.copyOf(ds.getBuffer(), ds.getSize());
    }

    static void put(ZipOutputStream z, String name, byte[] b, boolean stored) throws IOException {
        ZipEntry e = new ZipEntry(name);
        if (stored) {
            CRC32 crc = new CRC32(); crc.update(b);
            e.setMethod(ZipEntry.STORED); e.setSize(b.length); e.setCrc(crc.getValue());
        }
        z.putNextEntry(e); z.write(b); z.closeEntry();
    }

    public static void main(String[] a) throws Exception {
        Path sys = Path.of(a[0]), out = Path.of(a[1]);
        Files.createDirectories(out);
        List<ClassProvider> boot = new ArrayList<>();
        List<Path> jars = new ArrayList<>();
        // Primero el arranque, en su orden; luego las bibliotecas de Samsung.
        for (String n : "core ext framework android.policy services".split(" ")) jars.add(sys.resolve("framework/" + n + ".odex"));
        try (DirectoryStream<Path> d = Files.newDirectoryStream(sys.resolve("framework"), "*.odex")) {
            for (Path p : d) if (!jars.contains(p)) jars.add(p);
        }
        for (Path p : jars) boot.add(new DexClassProvider(odex(p)));
        int bad = 0;
        // --marco: las bibliotecas del teléfono, cada una en su .dex.
        if (a[2].equals("--marco")) {
            ClassPath cp = new ClassPath(boot, false, -1);
            for (Path p : jars) {
                String n = p.getFileName().toString().replace(".odex", "");
                if (n.matches("am|bmgr|ime|input|monkey|pm|svc|services|framework-tests|android.test.runner")) continue;
                dead = 0;
                try {
                    byte[] code = convert(cp, odex(p));
                    Files.write(out.resolve(n + ".dex"), code);
                    System.out.println(n + ": " + code.length / 1024 + " KB");
                } catch (Throwable t) { bad++; System.out.println(n + ": ERROR " + t + " <- " + t.getCause()); }
            }
            if (bad > 0) System.exit(1);
            return;
        }
        for (String app : Arrays.copyOfRange(a, 2, a.length)) {
            Path apk = sys.resolve("app/" + app + ".apk"), od = sys.resolve("app/" + app + ".odex"), dst = out.resolve(app + ".apk");
            try {
                if (!Files.exists(od)) { Files.copy(apk, dst, StandardCopyOption.REPLACE_EXISTING); System.out.println(app + ": copiada"); continue; }
                DexBackedOdexFile dex = odex(od);
                List<ClassProvider> cps = new ArrayList<>(boot);
                cps.add(new DexClassProvider(dex));
                dead = 0;
                byte[] code = convert(new ClassPath(cps, false, -1), dex);
                Path tmp = out.resolve("." + app + ".tmp");
                try (ZipFile in = new ZipFile(apk.toFile()); ZipOutputStream z = new ZipOutputStream(Files.newOutputStream(tmp))) {
                    for (Enumeration<? extends ZipEntry> en = in.entries(); en.hasMoreElements();) {
                        ZipEntry e = en.nextElement();
                        put(z, e.getName(), in.getInputStream(e).readAllBytes(), e.getMethod() == ZipEntry.STORED);
                    }
                    put(z, "classes.dex", code, false);
                }
                Files.move(tmp, dst, StandardCopyOption.REPLACE_EXISTING);
                System.out.println(app + ": convertida (" + code.length / 1024 + " KB de código, " + dead + " saltos muertos)");
            } catch (Throwable t) {
                bad++; System.out.println(app + ": ERROR " + t + (t.getCause() != null ? " <- " + t.getCause() : ""));
            }
        }
        if (bad > 0) System.exit(1);
    }
}
