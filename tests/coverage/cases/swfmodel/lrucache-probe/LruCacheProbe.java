import flash.util.LRUCache;
import java.lang.reflect.Field;
import java.util.Collection;
import java.util.Map;

/** Exercise LRUCache's hit/miss, ordering, purge and entry accessors. */
public class LruCacheProbe {
    static class Cache extends LRUCache {
        int purged;
        Cache(int initial, int max) { super(initial, max); }
        Cache(int initial, int max, int purge) { super(initial, max, purge); }
        protected Object fetchSerial(Object key) { return "v" + key; }
        protected void handleLRUElementPurged(Object key, Object value) { purged++; }
    }

    static class PlainCache extends LRUCache {
        PlainCache(int initial, int max) { super(initial, max); }
        protected Object fetchSerial(Object key) { return "v" + key; }
        // Deliberately does not override handleLRUElementPurged: covers the base hook.
    }

    public static void main(String[] args) {
        Cache c = new Cache(8, 4);
        c.setSize(8);
        c.getMaxSize(); c.getPurgeSize();

        c.put("a", "va");
        c.get("a");                       // head identity fast path
        c.put("b", "vb");
        c.put("c", "vc");
        c.get(new String("b"));           // map hit -> move to head
        c.get(new String("c"));           // map hit -> move to head
        c.get(new String("a"));           // tail -> head move
        c.get("d");                       // miss -> fetch + put
        c.size(); c.entrySet();
        try {
            Field mapField = LRUCache.class.getDeclaredField("map");
            mapField.setAccessible(true);
            Collection<?> entries = ((Map<?, ?>) mapField.get(c)).values();
            for (Object entry : entries) {
                entry.getClass().getMethod("getKey").invoke(entry);
                entry.getClass().getMethod("getValue").invoke(entry);
                entry.toString();
            }
        } catch (Throwable ignored) { }

        Cache rem = new Cache(8, 8);
        rem.put("a", "1"); rem.put("b", "2"); rem.put("c", "3");
        rem.remove("b");                  // middle
        rem.remove("a");                  // head
        rem.remove("c");                  // tail
        rem.remove("absent");
        rem.clear(); rem.size();

        Cache purge = new Cache(4, 2, 1);
        purge.put("a", "1"); purge.put("b", "2");
        purge.put("c", "3"); purge.put("d", "4");
        purge.get("a"); purge.size(); int purgedCount = purge.purged;

        // Base-class purge hook (no override) is also a reachable line.
        LRUCache plain = new PlainCache(4, 2);
        plain.put("a", "1"); plain.put("b", "2"); plain.put("c", "3");
        plain.size();

        System.out.println("LruCacheProbe done: purged=" + purgedCount);
    }
}
