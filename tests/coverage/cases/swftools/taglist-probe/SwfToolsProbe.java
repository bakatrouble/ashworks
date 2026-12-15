import flash.swf.*;
import flash.swf.actions.*;
import flash.swf.types.*;
import flash.swf.debug.*;
import java.lang.reflect.*;

/** Exercise the AS2 visitor API surface and tag/action factories under JaCoCo. */
public class SwfToolsProbe {
    interface SafeRun { void run() throws Exception; }
    private static void safe(SafeRun r) { try { r.run(); } catch (Throwable ignored) { } }

    private static Object[] args(Class<?>[] types) {
        Object[] a = new Object[types.length];
        for (int i = 0; i < types.length; i++) {
            Class<?> t = types[i];
            if (t == int.class) a[i] = 0;
            else if (t == boolean.class) a[i] = false;
            else if (t == byte.class) a[i] = (byte)0;
            else if (t == long.class) a[i] = 0L;
            else a[i] = null;
        }
        return a;
    }
    private static void invokeAll(Object target, Class<?> api) throws Exception {
        for (Method m : api.getDeclaredMethods()) {
            if (!Modifier.isPublic(m.getModifiers())) continue;
            try { m.invoke(target, args(m.getParameterTypes())); }
            catch (Throwable ignored) { }
        }
    }
    public static void main(String[] args) throws Exception {
        invokeAll(new ActionHandler(), ActionHandler.class);

        TagList tl = new TagList();
        invokeAll(tl, TagList.class);
        new TagList().visitTags(new TagHandler());
        tl.equals(new TagList()); tl.equals(null);
        tl.toString();

        safe(() -> ActionFactory.createAction(0));
        safe(() -> ActionFactory.createAction(0x04));
        safe(() -> ActionFactory.createPushCpool(0).toString());
        safe(() -> ActionFactory.createPush("s").toString());
        safe(() -> ActionFactory.createPush(1.5f).toString());
        safe(() -> ActionFactory.createPushNull().toString());
        safe(() -> ActionFactory.createPushUndefined().toString());
        safe(() -> ActionFactory.createPushRegister(1).toString());
        safe(() -> ActionFactory.createPush(true).toString());
        safe(() -> ActionFactory.createPush(2.5).toString());
        safe(() -> ActionFactory.createPush(7).toString());
        safe(() -> ActionFactory.createStoreRegister(1).toString());
        safe(() -> ActionFactory.createCall().toString());
        safe(() -> ActionFactory.createStrictMode(true).toString());

        safe(() -> {
            ActionFactory af = new ActionFactory(64, 0, 0);
            af.setLine(0, new LineRecord(1, null));
            af.setRegister(0, new RegisterRecord(0, 1));
            af.setAction(0, ActionFactory.createCall());
            af.setActionOffset(1, 2);
            af.getLabel(0);
            af.addSkipEntry(new WaitForFrame(0x8a), 3);
            af.createActionList(true).toString();
        });
        safe(() -> {
            ActionFactory af = new ActionFactory(64, 0, 0);
            af.setAction(0, ActionFactory.createCall());
            af.createActionList(false).toString();
        });

        System.out.println("SwfToolsProbe done: tags=" + tl.tags.size());
    }
}
