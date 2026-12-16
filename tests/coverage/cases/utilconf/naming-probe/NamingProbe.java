import flash.localization.LocalizationManager;
import flex2.compiler.AbstractDelegatingSubCompiler;
import flex2.compiler.AbstractSubCompiler;
import flex2.compiler.CompilationUnit;
import flex2.compiler.CompilerContext;
import flex2.compiler.ILocalizableMessage;
import flex2.compiler.Source;
import flex2.compiler.SymbolTable;
import flex2.compiler.as3.reflect.TypeTable;
import flex2.compiler.common.Configuration;
import flex2.compiler.io.LocalFile;
import flex2.compiler.util.AbstractLogger;
import flex2.compiler.util.Benchmark;
import flex2.compiler.util.CompilerMessage;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.NameFormatter;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.compiler.util.TraceExtension;
import flex2.compiler.util.URLPathResolver;
import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

/** Direct driver for residual logger / naming / trace / compilation-unit paths. */
public class NamingProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static CompilationUnit unit(String name, CompilerContext ctx) throws Exception {
        File f = new File(name).getAbsoluteFile();
        Source s = new Source(new LocalFile(f), name, name, null, false, false);
        Constructor<CompilationUnit> c = CompilationUnit.class.getDeclaredConstructor(
            Source.class, Object.class, CompilerContext.class);
        c.setAccessible(true);
        return c.newInstance(s, null, ctx);
    }

    public static void main(String[] args) throws Exception {
        LocalizationManager lm = new LocalizationManager();
        ThreadLocalToolkit.setLocalizationManager(lm);
        ThreadLocalToolkit.setLogger(new ConsoleLogger());

        call("AbstractLogger", () -> {
            ConsoleLogger l = new ConsoleLogger();
            l.init(lm);
            l.init(null);
            System.out.println("prefix=" + l.formatPrefix(lm, new CompilerMessage.CompilerInfo()));
            Method fed = AbstractLogger.class.getDeclaredMethod("formatExceptionDetail",
                ILocalizableMessage.class, LocalizationManager.class);
            fed.setAccessible(true);
            System.out.println("detail=" + fed.invoke(l,
                new CompilerMessage.CompilerInfo(new RuntimeException("boom")), lm));
            System.out.println("detail-none=" + fed.invoke(l, new CompilerMessage.CompilerInfo(), lm));
        });

        call("CompilerMessage", () -> {
            Throwable cause = new RuntimeException("cause");
            System.out.println(new CompilerMessage.CompilerInfo(cause).getMessage());
            System.out.println(new CompilerMessage.CompilerWarning(cause).getMessage());
            System.out.println(new CompilerMessage.CompilerError(cause).getMessage());
            System.out.println("str=" + new CompilerMessage.CompilerInfo());
        });

        call("Benchmark-timing", () -> {
            Benchmark b = new Benchmark();
            b.start();
            b.startTime("m1");
            b.startTime("m2");
            b.benchmark("m1");
            b.benchmark2("m2");
            b.benchmark2("m3", true);
            b.setTimeFilter(1);
            System.out.println("time=" + b.stopTime("m1") + "/" + b.stopTime("m2", true));
            b.totalTime();
        });
        call("Benchmark-memory", () -> {
            Benchmark b = new Benchmark();
            System.out.println("mem=" + b.getMemoryUsageInBytes());
            Method rpm = Benchmark.class.getDeclaredMethod("resetPeakMemoryUsage");
            rpm.setAccessible(true);
            rpm.invoke(b);
        });

        call("NameFormatter", () -> {
            System.out.println("colon=" + NameFormatter.toColon("Vector.<String>")
                + "/" + NameFormatter.toColon("Vector$String")
                + "/" + NameFormatter.toColon("a.b.C"));
            CompilerContext ctx = new CompilerContext();
            CompilationUnit u = unit("NF.as", ctx);
            System.out.println("name=" + NameFormatter.nameFromSource(u.getSource()));
            System.out.println("qname=" + NameFormatter.qNameFromSource(u.getSource()));
            Method cm = NameFormatter.class.getDeclaredMethod("classNameFromSource", Source.class);
            cm.setAccessible(true);
            System.out.println("class=" + cm.invoke(null, u.getSource()));
        });

        call("TraceExtension", () -> {
            CompilerContext ctx = new CompilerContext();
            CompilationUnit u = unit("Trace.as", ctx);
            SymbolTable st = new SymbolTable(new Configuration());
            TypeTable tt = new TypeTable(st);
            TraceExtension t = new TraceExtension();
            t.parse1(u, tt); t.parse2(u, tt);
            t.analyze1(u, tt); t.analyze2(u, tt); t.analyze3(u, tt); t.analyze4(u, tt);
            t.generate(u, tt);
        });

        call("URLPathResolver", () -> {
            URLPathResolver r = URLPathResolver.getSingleton();
            System.out.println("url=" + r.resolve(new File("NamingProbe.java").toURI().toURL().toString()));
            System.out.println("bad=" + r.resolve("not a url"));
        });

        call("CompilationUnit", () -> {
            CompilerContext ctx = new CompilerContext();
            CompilationUnit a = unit("CU.as", ctx);
            CompilationUnit b = unit("CU.as", ctx);
            System.out.println("eq=" + a.equals(a) + "/" + a.equals(b) + "/" + a.equals("x"));
            System.out.println("str=" + a);
            Field acc = CompilationUnit.class.getDeclaredField("accessibilityClasses");
            acc.setAccessible(true);
            java.util.Set<String> set = new java.util.HashSet<String>();
            set.add("p.Acc");
            acc.set(b, set);
            a.addAccessibilityClasses(b);
            a.addAccessibilityClasses(unit("NoAcc.as", ctx));
            System.out.println("acc=" + a.getAccessibilityClasses());
        });

        call("AbstractDelegatingSubCompiler", () -> {
            CompilerContext ctx = new CompilerContext();
            CompilationUnit u = unit("Delegate.as", ctx);
            CompilationUnit asc = unit("Delegate-asc.as", ctx);
            ctx.setAttribute("DelegateUnit", asc);
            ctx.setAttribute("LineNumberMap", new flex2.compiler.util.DualModeLineNumberMap("a", "b"));
            SymbolTable st = new SymbolTable(new Configuration());
            NoopSubCompiler sub = new NoopSubCompiler();
            sub.setDelegate(new NoopSubCompiler());
            System.out.println("pre=" + sub.preprocess(u.getSource()));
            sub.analyze4(u, st);
            sub.generate(u, st);
        });
    }

    static class NoopSubCompiler extends AbstractDelegatingSubCompiler {
        void setDelegate(AbstractSubCompiler d) { delegateSubCompiler = d; }
        public String getName() { return "noop"; }
        public CompilationUnit parse1(Source source, SymbolTable st) { return null; }
        public boolean isSupported(String mimeType) { return false; }
        public String[] getSupportedMimeTypes() { return new String[0]; }
        public void parse1(CompilationUnit u, SymbolTable st) {}
        public void analyze1(CompilationUnit u, SymbolTable st) {}
        public void analyze2(CompilationUnit u, SymbolTable st) {}
        public void analyze3(CompilationUnit u, SymbolTable st) {}
        public void postprocess(CompilationUnit u, SymbolTable st) {}
    }
}
