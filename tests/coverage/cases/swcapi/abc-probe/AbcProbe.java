import flex2.compiler.CompilationUnit;
import flex2.compiler.CompilerContext;
import flex2.compiler.Source;
import flex2.compiler.SymbolTable;
import flex2.compiler.abc.AbcCompiler;
import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.LocalFile;
import flex2.compiler.util.MimeMappings;
import java.io.File;

/** Direct exercise of AbcCompiler's static bytecode copy and AS3 parse/analyze phases. */
public class AbcProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        call("copy-bytecodes", () -> {
            byte[] abc = new byte[]{0, 1, 2, 3, 4, 5, 6, 7};
            Source s = new Source(new InMemoryFile(abc, "probe.abc", MimeMappings.ABC, 1L),
                                  "probe.abc", "probe", null, false, false);
            CompilationUnit unit = s.newCompilationUnit(null, new CompilerContext());
            AbcCompiler.copyBytecodes(s, unit);
            unit.bytes.size();
        });

        call("copy-bytecodes-empty", () -> {
            Source s = new Source(new InMemoryFile(new byte[0], "empty.abc", MimeMappings.ABC, 1L),
                                  "empty.abc", "empty", null, false, false);
            CompilationUnit unit = s.newCompilationUnit(null, new CompilerContext());
            AbcCompiler.copyBytecodes(s, unit);
        });

        call("copy-bytecodes-from-file", () -> {
            File f = new File("abc-probe-input.abc");
            java.nio.file.Files.write(f.toPath(), new byte[]{9, 8, 7, 6});
            Source s = new Source(new LocalFile(f), "abc-probe-input.abc", "input",
                                  null, false, false);
            CompilationUnit unit = s.newCompilationUnit(null, new CompilerContext());
            AbcCompiler.copyBytecodes(s, unit);
            unit.bytes.size();
        });

        call("error-classes", () -> {
            new AbcCompiler.NoBytecodeIsAvailable().getMessage();
            new AbcCompiler.BytecodeDecodingFailed().getMessage();
        });

        call("metadata", () -> {
            Configuration cfg = new Configuration();
            CompilerConfiguration cc = new CompilerConfiguration(cfg);
            AbcCompiler abc = new AbcCompiler(cc);
            abc.getName(); abc.isSupported(MimeMappings.ABC);
            abc.isSupported("text/plain"); abc.getSupportedMimeTypes();
            abc.addCompilerExtension(null);
            Source s = new Source(new InMemoryFile("x".getBytes("UTF-8"), "x.as", "text/plain", 1L),
                                  "x.as", "x", null, false, false);
            abc.preprocess(s);
            SymbolTable st = new SymbolTable(cfg);
            call("parse-analyze-generate", () -> {
                File src = new File("abc-probe-source.as");
                java.nio.file.Files.write(src.toPath(),
                    "package p { public class AbcProbeSource { public function f():int { return 1; } } }"
                    .getBytes("UTF-8"));
                Source as3 = new Source(new LocalFile(src), "abc-probe-source.as", "AbcProbeSource",
                                        null, false, true);
                CompilationUnit unit = abc.parse1(as3, st);
                abc.parse2(unit, st);
                abc.analyze1(unit, st);
                abc.analyze2(unit, st);
                abc.analyze3(unit, st);
                abc.analyze4(unit, st);
                abc.generate(unit, st);
                abc.postprocess(unit, st);
            });
        });

        System.out.println("abc probe done");
    }
}
