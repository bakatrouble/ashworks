package {
  import flash.text.Font;
  public class FontApp {
    [Embed(source="font.ttf", fontName="MyFont",
           mimeType="application/x-font-truetype",
           unicodeRange="U+0020-007E")]
    public static var MyFontCls:Class;
    public function FontApp() {
      Font.registerFont(MyFontCls);
      trace("font");
    }
  }
}
