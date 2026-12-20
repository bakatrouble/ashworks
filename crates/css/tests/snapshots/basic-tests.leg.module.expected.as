package
{
import flash.system.Security;
import flash.text.Font;
import mx.core.mx_internal;
import mx.modules.ModuleBase;
import mx.styles.CSSStyleDeclaration;
import mx.styles.StyleManager;
import mx.styles.IStyleManager2;
import mx.styles.IStyleModule;
 
 
 
[ExcludeClass]
public class GeneratedStyleModule extends ModuleBase implements IStyleModule
{
    /**
     * @private
     */
    private var selectors:Array = [];
    /**
     * @private
     */
    private var overrideMap:Object = {};
    /**
     * @private
     */
    private var effectMap:Object = {};
    /**
     * @private
     */
    private var unloadGlobal:Boolean;
    /**
     * @private
     */
    private var styleManager:IStyleManager2;
    /**
     * @private
     */
    private static var domainsAllowed:Boolean = allowDomains();
 
    /**
     * @private
     */
    private static function allowDomains():Boolean
    {
        // allowDomain not allowed in AIR
        if (Security.sandboxType != "application")
            Security.allowDomain("*");
        return true;
    }
    
 
    public function GeneratedStyleModule()
    {
        super();
    }
    
    public function setStyleDeclarations(styleManager:IStyleManager2):void
    {
        if (styleManager == null)
            styleManager = StyleManager.getStyleManager(null);
 
        this.styleManager = styleManager;
        
        var style:CSSStyleDeclaration;
        var keys:Array;
        var selectorString:String;
        var effects:Array;
        var addedEffects:Array;
 
        selectorString = "global";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("fontFamily", "Tahoma");
        keys.push("fontFamily");
        style.mx_internal::setLocalStyle("fontSize", 11);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle("color", 0x222222);
        keys.push("color");
 
        styleManager.stylesRoot = null;
        styleManager.initProtoChainRoots();
        unloadGlobal = true;
        selectorString = ".appTitle";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("fontWeight", "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle("fontSize", 16);
        keys.push("fontSize");
 
        selectorString = "Application";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("selectionColor", 0xD0DFE6);
        keys.push("selectionColor");
        style.mx_internal::setLocalStyle("rollOverColor", 0xE6F0F3);
        keys.push("rollOverColor");
        style.mx_internal::setLocalStyle("backgroundColor", 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle("fontFamily", "Verdana");
        keys.push("fontFamily");
 
        selectorString = "Panel";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("cornerRadius", 10);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle("marginTop", 0);
        keys.push("marginTop");
        style.mx_internal::setLocalStyle("marginLeft", 0);
        keys.push("marginLeft");
        style.mx_internal::setLocalStyle("marginRight", 0);
        keys.push("marginRight");
        style.mx_internal::setLocalStyle("marginBottom", 0);
        keys.push("marginBottom");
 
        selectorString = "Button";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("color", 0xFFFFFF);
        keys.push("color");
        style.mx_internal::setLocalStyle("disabledColor", 0x999999);
        keys.push("disabledColor");
        style.mx_internal::setLocalStyle("textRollOverColor", 0xFFFFFF);
        keys.push("textRollOverColor");
        style.mx_internal::setLocalStyle("fontFamily", "Verdana");
        keys.push("fontFamily");
        style.mx_internal::setLocalStyle("fontSize", 9);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle("fontWeight", "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle("cornerRadius", 8);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle("foo", 42);
        keys.push("foo");
 
        selectorString = "CheckBox";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("color", 0x000000);
        keys.push("color");
        style.mx_internal::setLocalStyle("fontSize", 10);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle("fontWeight", "normal");
        keys.push("fontWeight");
 
        selectorString = "RadioButton";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("color", 0x000000);
        keys.push("color");
        style.mx_internal::setLocalStyle("fontSize", 10);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle("fontWeight", "normal");
        keys.push("fontWeight");
 
        selectorString = "DataGrid";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("alternatingRowColors", [0xFFFCEC, 0xFFF6E2]);
        keys.push("alternatingRowColors");
        style.mx_internal::setLocalStyle("borderStyle", "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle("borderColor", 0xCCCCCC);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle("headerColor", 0xFAEED1);
        keys.push("headerColor");
        style.mx_internal::setLocalStyle("vGridLineColor", 0xCCCCCC);
        keys.push("vGridLineColor");
        style.mx_internal::setLocalStyle("color", 0x111111);
        keys.push("color");
        style.mx_internal::setLocalStyle("fontSize", 9);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle("textIndent", 4);
        keys.push("textIndent");
 
        selectorString = "ComboBox";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("color", 0x111111);
        keys.push("color");
        style.mx_internal::setLocalStyle("textRollOverColor", 0x111111);
        keys.push("textRollOverColor");
        style.mx_internal::setLocalStyle("fontSize", 9);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle("fontWeight", "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle("backgroundColor", 0xFFFCEC);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle("cornerRadius", 7);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle("marginLeft", 6);
        keys.push("marginLeft");
        style.mx_internal::setLocalStyle("selectionColor", 0xF5DCB2);
        keys.push("selectionColor");
        style.mx_internal::setLocalStyle("rollOverColor", 0xFAEED1);
        keys.push("rollOverColor");
 
        selectorString = "HSlider";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("tickColor", 0x666666);
        keys.push("tickColor");
        style.mx_internal::setLocalStyle("labelOffset", -3);
        keys.push("labelOffset");
        style.mx_internal::setLocalStyle("tickOffset", -3);
        keys.push("tickOffset");
        style.mx_internal::setLocalStyle("trackHighlight", true);
        keys.push("trackHighlight");
 
        selectorString = "Menu";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("openDuration", 250);
        keys.push("openDuration");
 
        selectorString = "TextInput";
 
        style = styleManager.getStyleDeclaration(selectorString);
 
        if (!style)
        {
            style = new CSSStyleDeclaration(null, styleManager);
            styleManager.setStyleDeclaration(selectorString, style, false);
            selectors.push(selectorString);
        }
 
        keys = overrideMap[selectorString];
 
        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }
 
        style.mx_internal::setLocalStyle("paddingTop", 5);
        keys.push("paddingTop");
 
    }
 
    public function unload():void
    {
        unloadOverrides();
        unloadStyleDeclarations();
 
        if (unloadGlobal)
        {
            styleManager.stylesRoot = null;
            styleManager.initProtoChainRoots();
        }
    }
 
    /**
     * @private
     */
    private function unloadOverrides():void
    {
        for (var selector:String in overrideMap)
        {
            var style:CSSStyleDeclaration = styleManager.getStyleDeclaration(selector);
 
            if (style != null)
            {
                var keys:Array = overrideMap[selector];
                var numKeys:int;
                var i:uint;
 
                if (keys != null)
                {
                    numKeys = keys.length;
 
                    for (i = 0; i < numKeys; i++)
                    {
                        style.mx_internal::clearOverride(keys[i]);
                    }
                }
 
                keys = effectMap[selector];
 
                if (keys != null)
                {
                    numKeys = keys.length;
                    var index:uint;
                    var effects:Array = style.mx_internal::effects;
 
                    for (i = 0; i < numKeys; i++)
                    {
                        index = effects.indexOf(numKeys[i]);
                        if (index >= 0)
                        {
                            effects.splice(index, 1);
                        }
                    }
                }
            }
        }
 
        overrideMap = null;
        effectMap = null;
    }
 
    /**
     * @private
     */
    private function unloadStyleDeclarations():void
    {
        var numSelectors:int = selectors.length;
 
        for (var i:int = 0; i < numSelectors; i++)
        {
            var selector:String = selectors[i];
            styleManager.clearStyleDeclaration(selector, false);
        }
 
        selectors = null;
    }
}
 
}
