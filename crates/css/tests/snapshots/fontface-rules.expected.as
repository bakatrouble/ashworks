package 
{
 
import mx.core.IFlexModuleFactory;
 
public class _FontFaceRules
{
    [Embed(fontFamily="TestFont", systemFont="T-26 Typeka Mix", source="fonts/magda-extra", fontStyle="italic", fontWeight="bold", embedAsCFF="true", unicodeRange="U+0-7F")]
    private static var _embed__font_TestFont_bold_italic:Class;
 
    public static function init(fbs:IFlexModuleFactory):void
    {
    }
}
 
}
