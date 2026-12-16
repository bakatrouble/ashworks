import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

import com.adobe.fxg.FXGVersion;
import com.adobe.internal.fxg.sax.FXGSAXScanner;
import com.adobe.internal.fxg.sax.FXGVersionHandlerRegistry;

/** FXGVersionHandlerRegistry residuals (fxgres): mobile-first registration
 *  in a fresh JVM, exact/major/missing version-handler lookups by version
 *  object and by double, latest-version selection, mobile handler init
 *  (first + initialized arms), and register/unregister arms. */
public class FxgSaxRegistryProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static Object callStatic(String name, Class<?>[] types, Object... args) {
        try {
            Method m = FXGVersionHandlerRegistry.class.getDeclaredMethod(name, types);
            m.setAccessible(true);
            return m.invoke(null, args);
        } catch (Throwable e) {
            throw new RuntimeException(e);
        }
    }

    static void initHandler(Object handler) {
        Class<?> c = handler.getClass();
        while (c != null) {
            try {
                Method m = c.getDeclaredMethod("init");
                m.setAccessible(true);
                m.invoke(handler);
                return;
            } catch (NoSuchMethodException e) {
                c = c.getSuperclass();
            } catch (Throwable e) {
                throw new RuntimeException(e);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        // Mobile registration first (fresh JVM): covers
        // registerKnownMobileHandlers + both mobile handler constructors.
        Object mobileDefault = callStatic("getDefaultMobileHandler", new Class<?>[]{});
        t(() -> callStatic("getDefaultHandler", new Class<?>[]{}));       // registered early-return
        t(() -> callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class}, FXGVersion.v1_0)); // exact
        t(() -> callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class}, FXGVersion.v2_0)); // exact
        t(() -> callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class},
            FXGVersion.newInstance(1.5)));                                 // major-version match
        t(() -> callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class},
            FXGVersion.newInstance(3.0)));                                 // no match -> null
        t(() -> callStatic("getVersionHandler", new Class<?>[]{double.class}, 2.0));
        t(() -> callStatic("getVersionHandler", new Class<?>[]{double.class}, 9.9));
        t(() -> callStatic("getLatestVersionHandler", new Class<?>[]{}));
        t(() -> callStatic("getVersionsForRegisteredHandlers", new Class<?>[]{}));

        // Mobile handler init(): body arm, then initialized early-return arm.
        Object mobileV1 = callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class}, FXGVersion.v1_0);
        Object mobileV2 = callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class}, FXGVersion.v2_0);
        t(() -> initHandler(mobileV1));
        t(() -> initHandler(mobileV1));
        t(() -> initHandler(mobileV2));
        t(() -> initHandler(mobileV2));
        t(() -> initHandler(mobileDefault));

        // Direct mobile handler construction (protected ctors) + init.
        t(() -> {
            try {
                Constructor<?> c = Class.forName(
                    "com.adobe.internal.fxg.sax.FXG_v1_0_Mobile_Handler").getDeclaredConstructor();
                c.setAccessible(true);
                Object inst = c.newInstance();
                initHandler(inst);
                initHandler(inst);
            } catch (Throwable ignored) { }
        });
        t(() -> {
            try {
                Constructor<?> c = Class.forName(
                    "com.adobe.internal.fxg.sax.FXG_v2_0_Mobile_Handler").getDeclaredConstructor();
                c.setAccessible(true);
                Object inst = c.newInstance();
                initHandler(inst);
                initHandler(inst);
            } catch (Throwable ignored) { }
        });

        // Registry constructor (implicit) via reflection.
        t(() -> {
            try {
                Constructor<FXGVersionHandlerRegistry> c =
                    FXGVersionHandlerRegistry.class.getDeclaredConstructor();
                c.setAccessible(true);
                c.newInstance();
            } catch (Throwable ignored) { }
        });

        // Scanner with mobile profile reuses the registered mobile handlers.
        t(() -> new FXGSAXScanner("mobile"));
        t(() -> new FXGSAXScanner("desktop"));

        // registerHandler with an existing handler present (getVersion arm),
        // then unregisterHandler, then a lookup that now misses v1.0.
        t(() -> {
            try {
                callStatic("registerHandler",
                    new Class<?>[]{FXGVersion.class,
                        Class.forName("com.adobe.internal.fxg.sax.FXGVersionHandler")},
                    FXGVersion.v1_0, mobileV1);
            } catch (Throwable ignored) { }
        });
        t(() -> callStatic("unregisterHandler", new Class<?>[]{FXGVersion.class}, FXGVersion.v1_0));
        t(() -> callStatic("getVersionHandler", new Class<?>[]{FXGVersion.class}, FXGVersion.v1_0));

        System.out.println("FxgSaxRegistryProbe done");
    }
}
