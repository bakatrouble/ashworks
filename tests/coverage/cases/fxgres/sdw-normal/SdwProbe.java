import java.io.File;

import flex2.compiler.config.ServicesDependenciesWrapper;

/** ServicesDependenciesWrapper constructor arms (fxgres). Arg[0] is the path
 *  of a stub flex.messaging.config.ServicesDependencies source file; it is
 *  compiled with the JDK javac binary into "." (which precedes the SDK lib
 *  on the classpath, so the stub shadows the real flex-messaging class)
 *  before the wrapper is constructed. Sibling cases carry the normal,
 *  throwing-ctor, abstract, and no-3-arg-ctor stub variants. */
public class SdwProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static File findJavac() {
        String home = System.getProperty("java.home");
        String[] candidates = {
            home + "/../bin/javac",
            home + "/bin/javac",
            "/usr/lib/jvm/java-8-openjdk/bin/javac"
        };
        for (String c : candidates) {
            File f = new File(c);
            if (f.isFile()) {
                return f;
            }
        }
        return new File("javac");
    }

    static void compileStub(String sourcePath) throws Exception {
        File javac = findJavac();
        ProcessBuilder pb = new ProcessBuilder(
            javac.getPath(), "--release", "8", "-d", ".", sourcePath);
        pb.redirectErrorStream(true);
        Process p = pb.start();
        java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        int n;
        java.io.InputStream in = p.getInputStream();
        while ((n = in.read(buf)) != -1) {
            bos.write(buf, 0, n);
        }
        byte[] out = bos.toByteArray();
        int rc = p.waitFor();
        if (rc != 0) {
            throw new IllegalStateException("stub javac exit " + rc + ": "
                + new String(out, "UTF-8"));
        }
    }

    public static void main(String[] args) throws Exception {
        compileStub(args[0]);
        File probe = new File("flex/messaging/config/ServicesDependencies.class");
        System.out.println("stub present: " + probe.isFile());

        ServicesDependenciesWrapper w =
            new ServicesDependenciesWrapper("services-config.xml",
                "flex.messaging.config.XPathClientConfigurationParser", "/ctx");
        t(() -> w.getLazyAssociations("dest"));
        t(() -> w.addLazyAssociation("dest", "assoc"));
        t(w::getServerConfigXmlInit);
        t(w::getImports);
        t(w::getReferences);
        t(w::getChannelClasses);
        t(() -> w.addChannelClass("com.example.Channel"));
        t(() -> w.addConfigPath("services-config.xml", 123L));
        t(w::getConfigPaths);

        System.out.println("SdwProbe done");
    }
}
