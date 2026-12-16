package widgets
{
    public class Theme
    {
        [Embed(source="../assets/font.ttf", fontName="WidgetFont", embedAsCFF="false")]
        public static var WidgetFont:Class;

        public static const VERSION:String = "1.0";
        public static function tint(c:uint):uint { return c | 0xff000000; }
    }
}
