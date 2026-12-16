import flex2.linker.DependencyWalker;
import flex2.linker.DependencyWalker.LinkState;
import java.util.*;
import java.lang.reflect.*;

public class DepWalkerProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static void run(LinkState state) {
        call("dump", () -> System.out.println("dump=" + DependencyWalker.dump(state)));
        call("traverse", () -> DependencyWalker.traverse(null, state, true, true, false, null));
        call("traverse2", () -> DependencyWalker.traverse(new ArrayList<String>(), state, false, false, true, null));
        call("resolve", () -> {
            Method m = DependencyWalker.class.getDeclaredMethod("resolve", String.class, LinkState.class,
                    boolean.class, boolean.class, boolean.class);
            m.setAccessible(true);
            m.invoke(null, "missing.Class", state, true, true, false);
        });
    }
    public static void main(String[] args) {
        call("state", () -> run(new LinkState(new ArrayList(), new HashSet(), new HashSet(), new HashSet<String>())));
    }
}
