import flash.localization.LocalizationManager;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.compiler.util.VelocityManager;
import org.apache.flex.forks.velocity.VelocityContext;
import org.apache.flex.forks.velocity.app.event.EventHandler;
import org.apache.flex.forks.velocity.runtime.RuntimeServices;
import org.apache.flex.forks.velocity.runtime.log.LogSystem;
import org.apache.flex.forks.velocity.util.introspection.Info;
import org.apache.flex.forks.velocity.util.introspection.UberspectImpl;

import java.lang.reflect.Field;

/** Drive VelocityManager's codegen context, util handlers, strict uberspect and logger. */
public class VelocityManagerProbe {
    static class RecordingLogSystem implements LogSystem {
        int lastLevel;
        String lastMessage;
        public void init(RuntimeServices rs) {}
        public void logVelocityMessage(int level, String message) {
            lastLevel = level; lastMessage = message;
        }
    }

    static class MyUtil extends VelocityManager.Util implements EventHandler {
        public int calls;
    }

    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        ThreadLocalToolkit.setLogger(new ConsoleLogger());

        VelocityContext c0 = VelocityManager.getCodeGenContext();
        VelocityContext c1 = VelocityManager.getCodeGenContext(new VelocityManager.Util());
        VelocityContext c2 = VelocityManager.getCodeGenContext(new MyUtil());
        System.out.println(c0.containsKey("util") && c1.containsKey("util") && c2.containsKey("util"));

        VelocityManager.Util util = new VelocityManager.Util();
        util.getTimeStamp();
        VelocityManager.Util.Now();
        util.methodException(String.class, "missing", new Exception("boom"));
        util.referenceInsert("$missing", null);
        util.referenceInsert("$present", "value");

        Info info = new Info("probe.vm", 12, 7);
        VelocityManager.StrictUberspectImpl u = new VelocityManager.StrictUberspectImpl();
        try { u.getPropertyGet("abc", "length", info); }
        catch (Throwable t) { System.out.println("uberspect get: " + t.getClass().getSimpleName()); }
        try { u.getPropertyGet("abc", "noSuchProperty", info); }
        catch (Throwable t) { System.out.println("uberspect miss: " + t.getClass().getSimpleName()); }
        try { u.getPropertyGet("abc", "bytes", info); }
        catch (Throwable t) { System.out.println("uberspect bytes: " + t.getClass().getSimpleName()); }
        try { u.getPropertySet("abc", "noSuchProperty", "x", info); }
        catch (Throwable t) { System.out.println("uberspect set: " + t.getClass().getSimpleName()); }
        try { u.getPropertySet(new StringBuilder(), "length", "x", info); }
        catch (Throwable t) { System.out.println("uberspect set2: " + t.getClass().getSimpleName()); }

        VelocityManager.Logger logger = new VelocityManager.Logger();
        logger.init(null);
        logger.logVelocityMessage(LogSystem.ERROR_ID,
            "VM #writeWatcher: error : too few arguments to macro. Wanted 1 got 0");
        logger.logVelocityMessage(LogSystem.ERROR_ID,
            "VM #writeEvaluationWatcherPart: error : too few arguments to macro. Wanted 2 got 0");
        logger.logVelocityMessage(LogSystem.ERROR_ID,
            "VM #writeWatcherBottom: error : too few arguments to macro. Wanted 1 got 0");
        logger.logVelocityMessage(LogSystem.ERROR_ID, "real error");
        logger.logVelocityMessage(LogSystem.WARN_ID, "warning");
        RecordingLogSystem als = new RecordingLogSystem();
        Field f = VelocityManager.Logger.class.getDeclaredField("als");
        f.setAccessible(true);
        f.set(logger, als);
        logger.logVelocityMessage(LogSystem.ERROR_ID, "forwarded");

        new VelocityManager.InitializationError("init");
        new VelocityManager.InvocationError("C", "m", "msg");
        new VelocityManager.TemplateReferenceIsNull("$x");
        new VelocityManager.GetMethodNotFound("t.vm", 1, 2, "p", "C");
        new VelocityManager.SetMethodNotFound("t.vm", 1, 2, "p", "C");

        try { VelocityManager.getTemplate("no-such-template-utility.vm"); }
        catch (RuntimeException e) { System.out.println("expected: " + e.getClass().getName()); }
        try { VelocityManager.getTemplate("no-such-template-utility.vm", "no-such-lib.vm"); }
        catch (RuntimeException e) { System.out.println("expected: " + e.getClass().getName()); }
        System.out.println(new UberspectImpl() != null);
    }
}
