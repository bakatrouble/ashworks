package bp {
    public class Config {
        public static const FIXED:String = "fixed";
        [Bindable] public static var shared:String = "s";
        public static var INSTANCE:bp.Inner = new bp.Inner();
    }
}
