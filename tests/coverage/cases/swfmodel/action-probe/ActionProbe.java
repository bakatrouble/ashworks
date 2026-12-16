import flash.swf.Action;
import flash.swf.ActionConstants;
import flash.swf.ActionHandler;
import flash.swf.types.ActionList;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

/** Exercise the AS2 Action opcode switch and the full ActionList container API. */
public class ActionProbe {
    interface Op { void run() throws Exception; }
    static void safe(Op op) { try { op.run(); } catch (Throwable ignored) { } }

    public static void main(String[] args) throws Exception {
        ActionHandler handler = new ActionHandler();

        // Every declared opcode constant dispatches one arm of Action.visit().
        for (Field f : ActionConstants.class.getFields()) {
            if (f.getType() != int.class) continue;
            safe(() -> new Action(f.getInt(null)).visit(handler));
        }
        // Internal opcodes fall through the default arm (assert disabled here).
        safe(() -> new Action(ActionList.sactionLabel).visit(handler));
        safe(() -> new Action(ActionList.sactionLineRecord).visit(handler));
        safe(() -> new Action(ActionList.sactionRegisterRecord).visit(handler));

        Action a = new Action(ActionConstants.sactionAdd);
        Action b = new Action(ActionConstants.sactionAdd);
        a.equals(b); a.equals(null); a.equals("x"); a.hashCode(); a.objectHashCode();
        a.toString();

        // protected helper Object equals(Object,Object) via reflection.
        try {
            Method eq = Action.class.getDeclaredMethod("equals", Object.class, Object.class);
            eq.setAccessible(true);
            eq.invoke(a, b, b);
            eq.invoke(a, b, null);
        } catch (Throwable ignored) { }

        // Index-mode list: constructors, append, grow, setAction, remove.
        ActionList indexed = new ActionList(false, 1);
        Action c1 = new Action(ActionConstants.sactionPlay);
        Action c2 = new Action(ActionConstants.sactionStop);
        Action c3 = new Action(ActionConstants.sactionTrace);
        indexed.append(c1); indexed.append(c2); indexed.append(c3); // triggers grow
        indexed.size(); indexed.getAction(0);
        indexed.indexOf(ActionConstants.sactionStop);
        indexed.indexOf(ActionConstants.sactionStop, 1);
        indexed.lastIndexOf(ActionConstants.sactionPlay);
        indexed.lastIndexOf(ActionConstants.sactionPlay, 2);
        indexed.setAction(0, new Action(ActionConstants.sactionAdd));
        indexed.remove(1);
        indexed.remove(0);
        indexed.toString();

        // Offset-mode list: insert/find binary search, duplicate offset, getOffset.
        ActionList offsets = new ActionList(true, 2);
        offsets.insert(0, new Action(ActionConstants.sactionAdd));
        offsets.insert(20, new Action(ActionConstants.sactionPop));
        offsets.insert(10, new Action(ActionConstants.sactionTrace)); // find() -> insert middle
        offsets.insert(20, new Action(ActionConstants.sactionPlay));  // used offset, real action
        offsets.insert(10, new Action(ActionList.sactionLabel));      // used offset, internal action
        offsets.getOffset(0); offsets.getOffset(offsets.size() - 1);
        offsets.setActionOffset(30, new Action(ActionConstants.sactionSubtract));
        offsets.visitAll(handler);
        offsets.visit(handler, 0, 1);
        offsets.toString();

        // equals / size / capacity constructor.
        ActionList plain = new ActionList();
        ActionList capacity = new ActionList(4);
        plain.equals(offsets); plain.equals(plain); plain.equals(null);
        plain.size(); plain.toString();
        plain.append(new Action(ActionConstants.sactionPlay));
        plain.visitAll(handler); // visit() on a list without offsets
        offsets.equals(plain);
        safe(() -> {
            Method find = ActionList.class.getDeclaredMethod("find", int.class);
            find.setAccessible(true);
            find.invoke(plain, 3); // find() with offsets == null
        });

        // visit skips Label/LineRecord offsets but still dispatches them.
        ActionList mixed = new ActionList(true, 4);
        mixed.insert(0, new Action(ActionList.sactionLabel));
        mixed.insert(0, new Action(ActionList.sactionLineRecord));
        mixed.insert(0, new Action(ActionConstants.sactionPlay));
        mixed.visitAll(handler);

        System.out.println("ActionProbe done: indexed=" + indexed.size()
                + " offsets=" + offsets.size());
    }
}
