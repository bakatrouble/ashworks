import flash.localization.LocalizationManager;
import flex2.compiler.ILocalizableMessage;
import flex2.compiler.Logger;
import flex2.compiler.util.Benchmark;
import flex2.compiler.util.CompilerControl;
import flex2.compiler.util.CompilerMessage;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.MimeMappings;
import flex2.compiler.util.ThreadLocalToolkit;

/** Direct driver for ConsoleLogger / AbstractLogAdapter / ThreadLocalToolkit. */
public class LoggerProbe {
    static class Adapter extends flex2.compiler.util.AbstractLogAdapter {
        Adapter(Logger original) { super(original); }
    }

    static void console(ConsoleLogger l) {
        l.errorCount(); l.warningCount();
        l.logInfo("info"); l.logDebug("debug"); l.logWarning("warn"); l.logError("error");
        l.logInfo("p", "info"); l.logDebug("p", "debug");
        l.logWarning("p", "warn"); l.logWarning("p", "warn", 1);
        l.logError("p", "error"); l.logError("p", "error", 1);
        l.logInfo("p", 2, "info"); l.logDebug("p", 2, "debug");
        l.logWarning("p", 2, "warn"); l.logWarning("p", 2, "warn", 1);
        l.logError("p", 2, "error"); l.logError("p", 2, "error", 1);
        l.logInfo("p", 2, 3, "info"); l.logDebug("p", 2, 3, "debug");
        l.logWarning("p", 2, 3, "warn"); l.logError("p", 2, 3, "error");
        l.logWarning("p", 2, 3, "warn", "a\tb");
        l.logWarning("p", 2, 3, "warn", "a\tb", 1);
        l.logError("p", 2, 3, "error", "a\tb");
        l.logError("p", 2, 3, "error", "a\tb", 1);
        l.log(new CompilerMessage.CompilerInfo());
        l.log(new CompilerMessage.CompilerWarning(), "a\tb");
        l.log(new CompilerMessage.CompilerError(), "a\tb");
        l.needsCompilation("p", "reason");
        l.includedFileUpdated("p");
        l.includedFileAffected("p");
    }

    static void adapter(Logger original) {
        Adapter a = new Adapter(original);
        a.setLocalizationManager(ThreadLocalToolkit.getLocalizationManager());
        a.errorCount(); a.warningCount();
        a.logInfo("info"); a.logDebug("debug"); a.logWarning("warn"); a.logError("error");
        a.logInfo("p", "info"); a.logDebug("p", "debug");
        a.logWarning("p", "warn"); a.logWarning("p", "warn", 1);
        a.logError("p", "error"); a.logError("p", "error", 1);
        a.logInfo("p", 2, "info"); a.logDebug("p", 2, "debug");
        a.logWarning("p", 2, "warn"); a.logWarning("p", 2, "warn", 1);
        a.logError("p", 2, "error"); a.logError("p", 2, "error", 1);
        a.logInfo("p", 2, 3, "info"); a.logDebug("p", 2, 3, "debug");
        a.logWarning("p", 2, 3, "warn"); a.logError("p", 2, 3, "error");
        a.logWarning("p", 2, 3, "warn", "src");
        a.logWarning("p", 2, 3, "warn", "src", 1);
        a.logError("p", 2, 3, "error", "src");
        a.logError("p", 2, 3, "error", "src", 1);
        a.log(new CompilerMessage.CompilerInfo());
        a.log(new CompilerMessage.CompilerWarning(), "src");
        a.needsCompilation("p", "reason");
        a.includedFileUpdated("p");
        a.includedFileAffected("p");
    }

    public static void main(String[] args) {
        LocalizationManager lm = new LocalizationManager();
        ThreadLocalToolkit.setLocalizationManager(lm);
        ThreadLocalToolkit.getLocalizationManager();

        // no-logger branches
        ThreadLocalToolkit.errorCount(); ThreadLocalToolkit.warningCount();
        ThreadLocalToolkit.logInfo("i"); ThreadLocalToolkit.logDebug("d");
        ThreadLocalToolkit.logWarning("w"); ThreadLocalToolkit.logError("e");
        ThreadLocalToolkit.logInfo("p", "i"); ThreadLocalToolkit.logDebug("p", "d");
        ThreadLocalToolkit.logWarning("p", "w"); ThreadLocalToolkit.logWarning("p", "w", 1);
        ThreadLocalToolkit.logError("p", "e"); ThreadLocalToolkit.logError("p", "e", 1);
        ThreadLocalToolkit.logInfo("p", 2, "i"); ThreadLocalToolkit.logDebug("p", 2, "d");
        ThreadLocalToolkit.logWarning("p", 2, "w"); ThreadLocalToolkit.logError("p", 2, "e");
        ThreadLocalToolkit.logInfo("p", 2, 3, "i"); ThreadLocalToolkit.logDebug("p", 2, 3, "d");
        ThreadLocalToolkit.logWarning("p", 2, 3, "w"); ThreadLocalToolkit.logError("p", 2, 3, "e");
        ThreadLocalToolkit.logWarning("p", 2, 3, "w", "src");
        ThreadLocalToolkit.logWarning("p", 2, 3, "w", "src", 1);
        ThreadLocalToolkit.logError("p", 2, 3, "e", "src");
        ThreadLocalToolkit.logError("p", 2, 3, "e", "src", 1);
        ThreadLocalToolkit.log(new CompilerMessage.CompilerInfo());
        ThreadLocalToolkit.log(new CompilerMessage.CompilerWarning(), "src");

        ConsoleLogger full = new ConsoleLogger();
        ConsoleLogger muted = new ConsoleLogger(false, false, false, false);
        ThreadLocalToolkit.setLogger(full);
        ThreadLocalToolkit.getLogger();

        // delegated branches
        ThreadLocalToolkit.errorCount(); ThreadLocalToolkit.warningCount();
        ThreadLocalToolkit.logInfo("i"); ThreadLocalToolkit.logDebug("d");
        ThreadLocalToolkit.logWarning("w"); ThreadLocalToolkit.logError("e");
        ThreadLocalToolkit.logInfo("p", "i"); ThreadLocalToolkit.logDebug("p", "d");
        ThreadLocalToolkit.logWarning("p", "w"); ThreadLocalToolkit.logWarning("p", "w", 1);
        ThreadLocalToolkit.logError("p", "e"); ThreadLocalToolkit.logError("p", "e", 1);
        ThreadLocalToolkit.logInfo("p", 2, "i"); ThreadLocalToolkit.logDebug("p", 2, "d");
        ThreadLocalToolkit.logWarning("p", 2, "w"); ThreadLocalToolkit.logError("p", 2, "e");
        ThreadLocalToolkit.logInfo("p", 2, 3, "i"); ThreadLocalToolkit.logDebug("p", 2, 3, "d");
        ThreadLocalToolkit.logWarning("p", 2, 3, "w"); ThreadLocalToolkit.logError("p", 2, 3, "e");
        ThreadLocalToolkit.logWarning("p", 2, 3, "w", "src");
        ThreadLocalToolkit.logWarning("p", 2, 3, "w", "src", 1);
        ThreadLocalToolkit.logError("p", 2, 3, "e", "src");
        ThreadLocalToolkit.logError("p", 2, 3, "e", "src", 1);
        ThreadLocalToolkit.log(new CompilerMessage.CompilerError());
        CompilerMessage cm = new CompilerMessage.CompilerError();
        ThreadLocalToolkit.log(cm, "p", 3, 4);
        ThreadLocalToolkit.log(cm, "p", 3, 4, "src");
        ThreadLocalToolkit.log(cm, "p", 3);
        ThreadLocalToolkit.log(cm, "p");

        console(full);
        console(muted);  // disabled early-return branches
        adapter(full);

        ThreadLocalToolkit.resetResolvedPaths();
        ThreadLocalToolkit.addResolvedPath("p", null);
        ThreadLocalToolkit.getResolvedPath("p");
        ThreadLocalToolkit.setPathResolver(null);
        ThreadLocalToolkit.getPathResolver();
        ThreadLocalToolkit.setBenchmark(new Benchmark());
        ThreadLocalToolkit.getBenchmark();
        ThreadLocalToolkit.resetBenchmark();
        ThreadLocalToolkit.setMimeMappings(new MimeMappings());
        ThreadLocalToolkit.setCompilerControl(new CompilerControl());
        ThreadLocalToolkit.getCompilerControl();
        ThreadLocalToolkit.setStandardDefs(null);
        ThreadLocalToolkit.getStandardDefs();
        ThreadLocalToolkit.setCompatibilityVersion(Integer.valueOf(4));
        ThreadLocalToolkit.getCompatibilityVersion();
        ThreadLocalToolkit.setLogger(null);
    }
}
