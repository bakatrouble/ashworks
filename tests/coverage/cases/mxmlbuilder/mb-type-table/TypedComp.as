package
{
    import mx.core.UIComponent;

    [Style(name="styleName", type="String")]
    public class TypedComp extends UIComponent
    {
        [Inspectable(category="General", enumeration="fast,slow")]
        public var kind:String = "fast";
        public var count:int = 0;
        public var cls:Class;
        public function TypedComp() { super(); }
    }
}
