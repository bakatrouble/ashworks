import flash.util.IntMap;
import flash.util.IntMapLRUCache;
import java.util.Iterator;
import java.util.Map;

/** Residual flash.util map/cache paths. */
public class IntMapProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        call("intmap-basic", () -> {
            IntMap m = new IntMap();
            m.capacity(); m.size();
            for (int i = 0; i < 300; i++) m.put(i, "v" + i);
            m.get(3); m.get(9999); m.contains(3); m.contains(9999);
            m.getNextAdjacent(3); m.getNextAdjacent(9999);
            m.remove(3); m.remove(9999);
            m.valuesToArray(new Object[0]); m.valuesToArray(new Object[400]);
            m.keySetToArray();
        });

        call("intmap-iterator", () -> {
            IntMap m = new IntMap(4);
            m.put(1, "a"); m.put(2, "b");
            Iterator<?> it = m.iterator();
            while (it.hasNext()) {
                @SuppressWarnings("unchecked")
                Map.Entry<Object, Object> e = (Map.Entry<Object, Object>) it.next();
                e.getKey(); e.getValue(); e.setValue("changed");
                it.remove();
            }
            m.clear(); m.size();
        });

        call("intmap-collision", () -> {
            IntMap m = new IntMap(2);
            // Keys that map to the same bucket force the adjacent/grow paths.
            for (int i = 0; i < 128; i++) m.put(i * 1024, i);
            for (int i = 0; i < 128; i++) m.get(i * 1024);
        });

        call("lrucache", () -> {
            IntMapLRUCache cache = new IntMapLRUCache(4, 8, 3) {
                @Override public Object fetch(int key) { return "fetched" + key; }
            };
            cache.size(); cache.getMaxSize(); cache.getPurgeSize(); cache.firstKey();
            for (int i = 0; i < 20; i++) {
                cache.put(i, "v" + i);
                cache.get(i);
                cache.get(i - 1);
            }
            cache.get(9999);
            cache.remove(2); cache.remove(9999);
            cache.setSize(4);
            cache.firstKey();
            cache.toString();
        });

        System.out.println("intmap probe done");
    }
}
