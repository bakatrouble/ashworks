import flex2.compiler.swc.SwcException;
import flex2.compiler.util.ThreadLocalToolkit;
import flash.localization.LocalizationManager;
import java.lang.reflect.Constructor;
import java.util.Locale;

/** Construct every SwcException subtype and exercise the base accessors. */
public class SwcExceptionProbe {
    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        int ok = 0, skip = 0;
        for (Class<?> cls : SwcException.class.getDeclaredClasses()) {
            try {
                Constructor<?>[] ctors = cls.getConstructors();
                if (ctors.length == 0) { skip++; continue; }
                Constructor<?> ctor = ctors[0];
                Class<?>[] types = ctor.getParameterTypes();
                Object[] vals = new Object[types.length];
                for (int i = 0; i < types.length; i++) {
                    if (types[i] == String.class) vals[i] = "probe";
                    else if (Exception.class.isAssignableFrom(types[i])) vals[i] = new java.io.IOException("probe");
                    else vals[i] = null;
                }
                Object ex = ctor.newInstance(vals);
                if (ex instanceof SwcException) {
                    SwcException se = (SwcException) ex;
                    se.getLevel(); se.getPath(); se.setPath("p"); se.getPath();
                    se.getLine(); se.setLine(3); se.getColumn(); se.setColumn(4);
                    se.getExceptionDetail(); se.isPathAvailable();
                    se.getMessage(); se.toString();
                    ok++;
                } else {
                    skip++;
                }
            } catch (Throwable t) {
                skip++;
                System.out.println("skip " + cls.getSimpleName() + " " + t.getClass().getSimpleName());
            }
        }
        // Warnings are part of the same source file.
        new SwcException.MetadataNotWritten().getMessage();
        new SwcException.DigestsNotWritten().toString();
        System.out.println("swc exception probe ok=" + ok + " skip=" + skip);
    }
}
