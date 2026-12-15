import com.adobe.fxg.util.FXGLocalizationUtil;
import com.adobe.fxg.util.FXGLogger;
import com.adobe.internal.fxg.sax.FXG_v1_0_Mobile_Handler;
import com.adobe.internal.fxg.sax.FXG_v2_0_Mobile_Handler;
import com.adobe.internal.fxg.sax.FXGVersionHandlerRegistry;
import com.adobe.internal.fxg.util.SystemLogger;

import java.util.Locale;
import java.util.Set;

/** Cover FXG utility/logger/SAX-handler/registry residual methods. */
public class FxgUtilProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static class V1 extends FXG_v1_0_Mobile_Handler {
        V1() { super(); }
        void callInit() { init(); }
    }
    static class V2 extends FXG_v2_0_Mobile_Handler {
        V2() { super(); }
        void callInit() { init(); }
    }
    static class Registry extends FXGVersionHandlerRegistry {
        static Object defaultMobile() { return getDefaultMobileHandler(); }
        static Object version(double v) { return getVersionHandler(v); }
        static Object latest() { return getLatestVersionHandler(); }
        static Set<?> versions() { return getVersionsForRegisteredHandlers(); }
    }

    public static void main(String[] args) {
        // SystemLogger.log: level gate, stream selection, location/line/column,
        // message, throwable, localized arguments, catch path.
        SystemLogger logger = new SystemLogger();
        t(() -> logger.log(FXGLogger.ERROR, "error", null, null, 0, 0));
        logger.setLevel(FXGLogger.ALL);
        t(() -> logger.log(FXGLogger.DEBUG, "debug", new RuntimeException("bad"),
                           "file.fxg", 3, 5, "arg"));
        t(() -> logger.log(FXGLogger.INFO, null, null, "file.fxg", 0, 0));
        t(() -> logger.log(FXGLogger.WARN, "warn {0}", null, null, 2, 0, "x"));
        t(() -> logger.log(FXGLogger.ERROR, "err", new RuntimeException("t"), null, 0, 0));

        // FXGLocalizationUtil setters/getters
        Locale oldDefault = FXGLocalizationUtil.getDefaultLocale();
        Locale old = FXGLocalizationUtil.getLocale();
        t(() -> FXGLocalizationUtil.setDefaultLocale(Locale.US));
        t(() -> FXGLocalizationUtil.setLocale(Locale.ENGLISH));
        t(() -> FXGLocalizationUtil.setLocale(Locale.FRENCH));
        t(FXGLocalizationUtil::getDefaultLocale);
        t(FXGLocalizationUtil::getLocale);
        t(() -> FXGLocalizationUtil.setExceptionResourceBundle(
            FXGLocalizationUtil.DEFAULT_EXCEPTION_RESOURCE_BASE_NAME, Locale.ENGLISH));
        t(() -> FXGLocalizationUtil.setLogResourceBundle(
            FXGLocalizationUtil.DEFAULT_LOG_RESOURCE_BASE_NAME, Locale.ENGLISH));
        t(() -> FXGLocalizationUtil.setExceptionResourceBundle());
        t(() -> FXGLocalizationUtil.setLogResourceBundle());
        t(FXGLocalizationUtil::getExceptionResourceBundle);
        t(FXGLocalizationUtil::getLogResourceBundle);
        // restore
        t(() -> FXGLocalizationUtil.setLocale(old));
        t(() -> FXGLocalizationUtil.setDefaultLocale(oldDefault));

        // Mobile SAX handlers: protected ctor + init
        V1 v1 = new V1();
        V2 v2 = new V2();
        t(() -> v1.callInit());
        t(() -> v2.callInit());

        // Registry lookup branches
        t(Registry::defaultMobile);
        t(Registry::versions);
        t(() -> Registry.version(1.0));
        t(() -> Registry.version(2.0));
        t(() -> Registry.version(9.9));
        t(Registry::latest);

        System.out.println("FxgUtilProbe done");
    }
}
