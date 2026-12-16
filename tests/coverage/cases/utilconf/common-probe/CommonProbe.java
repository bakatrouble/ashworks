import flex2.compiler.common.ConfigurationPathResolver;
import flex2.compiler.common.FontsConfiguration;
import flex2.compiler.common.FontsConfiguration.Languages;
import flex2.compiler.common.FramesConfiguration;
import flex2.compiler.common.LocalFilePathResolver;
import flex2.compiler.common.NamespacesConfiguration;
import flex2.compiler.common.PathResolver;
import flex2.compiler.config.ConfigurationBuffer;
import flex2.compiler.config.ConfigurationValue;
import flex2.compiler.config.ServicesDependenciesWrapper;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.compiler.io.VirtualFile;
import java.io.File;
import java.lang.reflect.Constructor;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Direct driver for residual compiler.common / services config plumbing. */
public class CommonProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static ConfigurationValue cv(String source) throws Exception {
        ConfigurationBuffer b = new ConfigurationBuffer(flex2.compiler.common.CompilerConfiguration.class);
        Constructor<ConfigurationValue> ctor = ConfigurationValue.class.getDeclaredConstructor(
            ConfigurationBuffer.class, String.class, List.class, String.class, int.class, String.class);
        ctor.setAccessible(true);
        return ctor.newInstance(b, "debug", Arrays.asList("true"), source, 1, null);
    }

    public static void main(String[] args) throws Exception {
        File marker = new File("common-probe.txt").getAbsoluteFile();
        Files.write(marker.toPath(), "probe".getBytes("UTF-8"));

        call("FontsConfiguration-getters", () -> {
            FontsConfiguration fc = new FontsConfiguration();
            fc.setCompilerConfiguration(new flex2.compiler.common.CompilerConfiguration(
                new flex2.compiler.common.Configuration()));
            System.out.println("top=" + fc.getTopLevelManager());
            fc.setTopLevelManager(null);
            System.out.println("top-null=" + fc.getTopLevelManager());
        });
        call("FontsConfiguration-lists", () -> {
            FontsConfiguration fc = new FontsConfiguration();
            System.out.println("paths=" + fc.getLocalFontPaths() + " managers=" + fc.getManagers());
            System.out.println("cached=" + fc.getMaxCachedFonts() + " glyphs=" + fc.getMaxGlyphsPerFace());
            Languages langs = fc.getLanguagesConfiguration();
            System.out.println("langMulti=" + Languages.getLanguageRangeInfo().allowMultiple());
        });

        call("NamespacesConfiguration", () -> {
            NamespacesConfiguration nc = new NamespacesConfiguration();
            Map<String, List<VirtualFile>> mm = new HashMap<String, List<VirtualFile>>();
            nc.setManifestMappings(mm);
            System.out.println("ns=" + Arrays.toString(nc.getNamespace()) + " maps=" + nc.getManifestMappings());
            nc.setConfigPathResolver(new ConfigurationPathResolver());
            ThreadLocalToolkit.setPathResolver(new PathResolver());
            try {
                nc.cfgNamespace(cv("probe"), Arrays.asList("urn:probe", marker.getAbsolutePath()));
            } catch (Throwable t) {
                System.out.println("cfgNamespace skipped: " + t.getClass().getSimpleName());
            }
            System.out.println("ns-after=" + Arrays.toString(nc.getNamespace()));
        });

        call("FramesConfiguration", () -> {
            FramesConfiguration f = new FramesConfiguration();
            System.out.println("frames=" + f.getFrameList() + " multi=" + FramesConfiguration.getFrameInfo().allowMultiple());
        });

        call("ConfigurationPathResolver", () -> {
            ConfigurationPathResolver r = new ConfigurationPathResolver();
            System.out.println("abs=" + r.resolve(marker.getAbsolutePath()));
            r.setRoot(marker.getParent());
            System.out.println("root-rel=" + r.resolve(marker.getName()));
            System.out.println("vf=" + ConfigurationPathResolver.getVirtualFile(
                marker.getAbsolutePath(), r, cv("probe")));
        });

        call("PathResolver", () -> {
            PathResolver pr = new PathResolver();
            SingleResolver sr = new SingleResolver();
            pr.addSinglePathResolver(sr);
            System.out.println("res=" + pr.resolve(sr, marker.getName()));
            System.out.println("res2=" + pr.resolve(marker.getAbsolutePath()));
            pr.removeSinglePathResolver(sr);
            System.out.println("after-remove=" + pr.resolve((SingleResolver) null, marker.getName()));
        });

        call("LocalFilePathResolver", () -> {
            LocalFilePathResolver lr = LocalFilePathResolver.getSingleton();
            System.out.println("local=" + lr.resolve(marker.getAbsolutePath()));
            System.out.println("local-missing=" + lr.resolve("no-such-common-probe-file"));
        });

        call("ServicesDependenciesWrapper", () -> {
            ServicesDependenciesWrapper w = new ServicesDependenciesWrapper(
                marker.getAbsolutePath(), "flex.messaging.config.ServicesDependencies", "/");
            System.out.println("lazy=" + w.getLazyAssociations("probe"));
            System.out.println("init=" + w.getServerConfigXmlInit());
            System.out.println("imports=" + w.getImports());
            System.out.println("refs=" + w.getReferences());
        });
    }

    static class SingleResolver implements flex2.compiler.common.SinglePathResolver {
        public VirtualFile resolve(String path) {
            return new flex2.compiler.io.LocalFile(new File(path).getAbsoluteFile());
        }
    }
}
