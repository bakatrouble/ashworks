package metarich {
    [ResourceBundle("strings")]
    [IconFile("icon.png")]
    [RequiresLicense("com.example.License")]
    [Frame(width="200", height="100")]
    [SkinState("up")]
    [Effect(name="fade", event="fadeIn")]
    [Event(name="changed", type="flash.events.Event")]
    [Mixin("com.example.Mixin")]
    [SWF(width="400", height="300")]
    public class MetaRich {
        [ArrayElementType("int")]
        public var nums:Array;
        [InstanceType("mx.collections.ArrayCollection")]
        public var coll:*;
        [PercentProxy("percent")]
        public var width:Number;
        private var _v:int;
        [Bindable]
        public var value:int;
    }
}
