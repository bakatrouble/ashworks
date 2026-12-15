import flash.localization.LocalizationManager;
import flex2.compiler.extensions.ExtensionManager;
import flex2.compiler.extensions.IConfigurableExtension;
import flex2.compiler.extensions.IMxmlcExtension;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ThreadLocalToolkit;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.jar.Attributes;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;

/** Drive ExtensionManager's public getters and private manifest/class loading paths. */
public class ExtensionManagerProbe {
    public static class ProbeExt implements IMxmlcExtension, IConfigurableExtension {
        public ProbeExt() {}
        public void run(String[] args) {}
        public void configure(List<String> parameters) { parameters.size(); }
    }

    public static class NoCtorExt implements IMxmlcExtension {
        private NoCtorExt() {}
        public void run(String[] args) {}
    }

    static Map<String, List<String>> map(String path) {
        Map<String, List<String>> m = new HashMap<String, List<String>>();
        m.put(path, Arrays.asList("p1", "p2"));
        return m;
    }

    static void makeJar(String path, String extNames) throws IOException {
        Manifest mf = new Manifest();
        Attributes a = mf.getMainAttributes();
        a.put(Attributes.Name.MANIFEST_VERSION, "1.0");
        if (extNames != null) {
            a.putValue("extensions-mxmlc", extNames);
        }
        JarOutputStream out = new JarOutputStream(new FileOutputStream(path), mf);
        out.close();
    }

    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        ThreadLocalToolkit.setLogger(new ConsoleLogger());

        // empty maps: each public entry point's null branch
        ExtensionManager.getPreLinkExtensions(null);
        ExtensionManager.getMxmlcExtensions(null);
        ExtensionManager.getCompcExtensions(null);
        ExtensionManager.getLibraryExtensions(null);
        ExtensionManager.getApplicationExtensions(null);
        ExtensionManager.getPreCompileExtensions(null);

        // missing extension file: each entry point's InvalidExtensionFileError branch
        String missing = "no-such-extension.jar";
        ExtensionManager.getPreLinkExtensions(map(missing));
        ExtensionManager.getMxmlcExtensions(map(missing));
        ExtensionManager.getCompcExtensions(map(missing));
        ExtensionManager.getLibraryExtensions(map(missing));
        ExtensionManager.getApplicationExtensions(map(missing));
        ExtensionManager.getPreCompileExtensions(map(missing));

        // no manifest attribute -> empty set
        makeJar("ext-empty.jar", null);
        ExtensionManager.getMxmlcExtensions(map("ext-empty.jar"));

        // non-jar file -> IOException while reading the manifest
        FileOutputStream bad = new FileOutputStream("ext-bad.jar");
        bad.write("not a jar".getBytes("UTF8"));
        bad.close();
        ExtensionManager.getMxmlcExtensions(map("ext-bad.jar"));

        // valid extension class, configurable, loaded from the parent classloader
        makeJar("ext-valid.jar", "ExtensionManagerProbe$ProbeExt");
        System.out.println(ExtensionManager.getMxmlcExtensions(map("ext-valid.jar")).size());

        // class not found
        makeJar("ext-missing-class.jar", "no.such.Extension");
        ExtensionManager.getMxmlcExtensions(map("ext-missing-class.jar"));

        // class of the wrong interface
        makeJar("ext-wrong-kind.jar", "java.lang.String");
        ExtensionManager.getMxmlcExtensions(map("ext-wrong-kind.jar"));

        // class that cannot be instantiated
        makeJar("ext-no-ctor.jar", "ExtensionManagerProbe$NoCtorExt");
        ExtensionManager.getMxmlcExtensions(map("ext-no-ctor.jar"));

        // error constructors
        new ExtensionManager.InvalidExtensionFileError("msg");
        new ExtensionManager.FailToInstanciateError("msg");
        new ExtensionManager.UnexistentExtensionError("name");
        new ExtensionManager.InvalidExtensionKindError(String.class, IMxmlcExtension.class);
        System.out.println(new ArrayList<Object>().size() + new File(".").list().length);
    }
}
