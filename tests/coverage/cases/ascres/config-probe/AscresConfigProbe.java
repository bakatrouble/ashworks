import flex2.compiler.config.CommandLineConfigurator;
import flex2.compiler.config.ConfigurationBuffer;
import flash.localization.LocalizationManager;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/** Residual CommandLineConfigurator paths: bare "--" with no default var
 *  (parse line 101), fixed-arg-count underflow throw (line 252), the
 *  sole-"advanced"-keyword usage branch (lines 416-417) and the default-var
 *  flag in getSyntaxDescription (lines 591-592). */
public class AscresConfigProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static ConfigurationBuffer buf() {
        return new ConfigurationBuffer(flex2.compiler.common.CompilerConfiguration.class);
    }

    public static void main(String[] args) throws Exception {
        LocalizationManager lm = new LocalizationManager();
        flex2.compiler.util.ThreadLocalToolkit.setLocalizationManager(lm);

        // "--" separator with a default var assigns the rest to it (covered path);
        // without one it drops to START mode (line 101) and following tokens parse fresh.
        call("parse-dashdash-default", () -> {
            ConfigurationBuffer b = buf();
            CommandLineConfigurator.parse(b, "source-path", new String[] { "-debug=true", "--", "a", "b" });
            System.out.println("dashdash-default ok");
        });
        call("parse-dashdash-nodefault", () -> {
            ConfigurationBuffer b = buf();
            CommandLineConfigurator.parse(b, null, new String[] { "-debug=true", "--", "-warnings=false" });
            System.out.println("dashdash-nodefault ok");
        });

        // Fixed-arg-count var (-define takes 2) under-supplied before the next
        // var: EXEC handler throws IncorrectArgumentCount (line 252).
        call("parse-define-underflow", () -> {
            ConfigurationBuffer b = buf();
            CommandLineConfigurator.parse(b, null, new String[] { "-define=ONLYONE", "-debug=true" });
            System.out.println("define-underflow no-throw");
        });
        call("parse-define-underflow-eof", () -> {
            ConfigurationBuffer b = buf();
            CommandLineConfigurator.parse(b, null, new String[] { "-define=ONLYONE" });
            System.out.println("define-underflow-eof no-throw");
        });
        // Space-separated form hits the EXEC terminator throw (line 252):
        // "-define=ONLYONE" hits the end-of-args check (line 295) instead.
        call("parse-define-space-underflow", () -> {
            ConfigurationBuffer b = buf();
            CommandLineConfigurator.parse(b, null, new String[] { "-define", "ONLYONE", "-debug=true" });
            System.out.println("define-space-underflow no-throw");
        });
        call("brief-and-syntax", () -> {
            System.out.println("brief=" + CommandLineConfigurator.brief("mxmlc", "debug", lm, "flex"));
            System.out.println("syntax=" + CommandLineConfigurator.getSyntaxDescription("mxmlc", "debug", false, lm, "flex"));
        });

        // usage() with exactly one keyword "advanced": all=true, "*" added
        // (416-417); defaultVar="debug" also hits the per-var Default flag
        // (591-592) when the var loop reaches "debug".
        call("usage-advanced-only", () -> {
            ConfigurationBuffer b = buf();
            Set<String> kw = new HashSet<String>(Arrays.asList("advanced"));
            String u = CommandLineConfigurator.usage("mxmlc", "debug", b, kw, lm, "flex");
            System.out.println("usage advanced len=" + u.length());
        });
        call("usage-debug-var", () -> {
            ConfigurationBuffer b = buf();
            Set<String> kw = new HashSet<String>(Arrays.asList("debug"));
            String u = CommandLineConfigurator.usage("mxmlc", "debug", b, kw, lm, "flex");
            System.out.println("usage debug len=" + u.length());
            Set<String> kw2 = new HashSet<String>(Arrays.asList("advanced", "debug"));
            String u2 = CommandLineConfigurator.usage("mxmlc", "debug", b, kw2, lm, "flex");
            System.out.println("usage advanced+debug len=" + u2.length());
        });

        System.out.println("ascres config probe done");
    }
}
