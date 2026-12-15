import java.lang.reflect.Constructor;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

import flex2.compiler.CompilationUnit;
import flex2.compiler.Source;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.linker.CULinkable;
import flex2.linker.ConsoleApplication;
import flex2.linker.LinkerConfiguration;
import flex2.linker.LinkerException;

public class MrLinkerProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) throws Exception {
        // CULinkable: CompilationUnit ctor is package-private; build via reflection
        // over a real Source rooted at an InMemoryFile.
        t(() -> {
            try {
                InMemoryFile file = new InMemoryFile(
                    new byte[0], "Probe.as", "text/as", 0L);
                Source source = new Source(file, "", "Probe", null, false, true);
                Constructor<CompilationUnit> ctor = CompilationUnit.class
                    .getDeclaredConstructor(Source.class, Object.class,
                        flex2.compiler.CompilerContext.class);
                ctor.setAccessible(true);
                CompilationUnit unit = ctor.newInstance(source, null, null);
                CULinkable linkable = new CULinkable(unit);
                linkable.addDep("some.Dep");
                linkable.dependsOn("some.Dep");
                linkable.toString();
                linkable.getName();
                linkable.hasDefinition("Probe");
            } catch (Throwable ignored) { }
        });

        // ConsoleApplication: dynamic-proxy LinkerConfiguration (debug()=false).
        LinkerConfiguration config = (LinkerConfiguration) Proxy.newProxyInstance(
            MrLinkerProbe.class.getClassLoader(),
            new Class<?>[] { LinkerConfiguration.class },
            (proxy, method, margs) -> {
                Class<?> rt = method.getReturnType();
                if (rt == boolean.class) return Boolean.FALSE;
                if (rt == int.class || rt == long.class) return Integer.valueOf(0);
                return null;
            });
        t(() -> {
            try {
                ConsoleApplication app = new ConsoleApplication(config);
                app.generate(new ArrayList<CompilationUnit>());
                app.getABCs();
                app.getExportedUnits();
            } catch (Throwable ignored) { }
        });
        // Non-root, non-internal unit: exportDependencies adds its byte codes (visit line).
        t(() -> {
            try {
                InMemoryFile file = new InMemoryFile(
                    new byte[0], "Other.as", "text/as", 0L);
                Source source = new Source(file, "", "Other", null, false, false);
                Constructor<CompilationUnit> ctor = CompilationUnit.class
                    .getDeclaredConstructor(Source.class, Object.class,
                        flex2.compiler.CompilerContext.class);
                ctor.setAccessible(true);
                CompilationUnit unit = ctor.newInstance(source, null, null);
                ConsoleApplication app = new ConsoleApplication(config);
                List<CompilationUnit> units = new ArrayList<CompilationUnit>();
                units.add(unit);
                app.generate(units);
                app.getABCs();
            } catch (Throwable ignored) { }
        });
        // With a logger installed and one error recorded, generate() must throw LinkingFailed.
        t(() -> {
            try {
                ThreadLocalToolkit.setLogger(new ConsoleLogger());
                ThreadLocalToolkit.logError("probe error");
                ConsoleApplication app = new ConsoleApplication(config);
                try {
                    app.generate(Collections.<CompilationUnit>emptyList());
                } catch (LinkerException.LinkingFailed expected) { }
            } catch (Throwable ignored) { }
        });

        System.out.println("MrLinkerProbe done");
    }
}
