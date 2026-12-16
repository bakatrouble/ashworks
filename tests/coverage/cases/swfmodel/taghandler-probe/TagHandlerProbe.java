import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

/** Exercise the TagHandler visitor API and MovieDecoder's per-tag frame/singleton logic. */
public class TagHandlerProbe {
    interface Op { void run() throws Exception; }
    static void safe(Op op) { try { op.run(); } catch (Throwable ignored) { } }

    static Object[] args(Class<?>[] types) {
        Object[] a = new Object[types.length];
        for (int i = 0; i < types.length; i++) {
            Class<?> t = types[i];
            if (t == int.class) a[i] = 0;
            else if (t == boolean.class) a[i] = false;
            else if (t == byte.class) a[i] = (byte) 0;
            else if (t == long.class) a[i] = 0L;
            else a[i] = null;
        }
        return a;
    }

    public static void main(String[] argv) throws Exception {
        // All no-op visitor methods on the base handler.
        TagHandler base = new TagHandler();
        for (Method m : TagHandler.class.getDeclaredMethods()) {
            if (!Modifier.isPublic(m.getModifiers())) continue;
            safe(() -> m.invoke(base, args(m.getParameterTypes())));
        }

        Movie movie = new Movie();
        MovieDecoder md = new MovieDecoder(movie);
        md.header(new Header());

        // Singleton tags: call twice so the duplicate-error arms execute.
        md.debugID(new DebugID(new FlashUUID()));
        md.debugID(new DebugID(new FlashUUID()));
        md.enableDebugger(new EnableDebugger("pw"));
        md.enableDebugger(new EnableDebugger("pw"));
        md.enableDebugger2(new EnableDebugger("pw2"));
        md.frameLabel(new FrameLabel());
        md.frameLabel(new FrameLabel());
        md.protect(new GenericTag(TagValues.stagProtect));
        md.protect(new GenericTag(TagValues.stagProtect));
        md.scriptLimits(new ScriptLimits(1, 2));
        md.scriptLimits(new ScriptLimits(3, 4));
        md.setBackgroundColor(new SetBackgroundColor(0));
        md.setBackgroundColor(new SetBackgroundColor(1));
        md.fileAttributes(new FileAttributes());
        md.fileAttributes(new FileAttributes());
        md.enableTelemetry(new EnableTelemetry());
        md.enableTelemetry(new EnableTelemetry());
        md.metadata(new Metadata());
        md.defineSceneAndFrameLabelData(new DefineSceneAndFrameLabelData());
        md.symbolClass(new SymbolClass());

        // Frame tags.
        md.doAction(new DoAction(new ActionList()));
        md.doInitAction(new DoInitAction());
        md.doABC(new DoABC());
        ExportAssets exports = new ExportAssets();
        exports.exports.add(new DefineShape(TagValues.stagDefineShape));
        md.exportAssets(exports);
        md.importAssets(new ImportAssets(TagValues.stagImportAssets));
        md.importAssets2(new ImportAssets(TagValues.stagImportAssets2));
        md.placeObject(new PlaceObject(TagValues.stagPlaceObject));
        md.placeObject2(new PlaceObject(TagValues.stagPlaceObject2));
        md.placeObject3(new PlaceObject(TagValues.stagPlaceObject3));
        md.removeObject(new RemoveObject(TagValues.stagRemoveObject));
        md.removeObject2(new RemoveObject(TagValues.stagRemoveObject2));
        md.setTabIndex(new SetTabIndex(1, 2));
        md.showFrame(new ShowFrame());

        // Control/tag collectors.
        md.soundStreamBlock(new GenericTag(TagValues.stagSoundStreamBlock));
        md.soundStreamHead(new SoundStreamHead(TagValues.stagSoundStreamHead));
        md.soundStreamHead2(new SoundStreamHead(TagValues.stagSoundStreamHead2));
        md.startSound(new StartSound());
        md.unknown(new GenericTag(999));
        md.videoFrame(new VideoFrame());
        md.productInfo(new ProductInfo(0L));
        md.defineButtonCxform(new DefineButtonCxform());
        md.defineButtonSound(new DefineButtonSound());
        md.defineFont(new DefineFont1());
        md.defineFont2(new DefineFont2());
        md.defineFont3(new DefineFont3());
        md.defineFontAlignZones(new DefineFontAlignZones());
        md.csmTextSettings(new CSMTextSettings());
        md.defineFontName(new DefineFontName());
        md.finish();

        System.out.println("TagHandlerProbe done: frames=" + movie.frames.size());
    }
}
