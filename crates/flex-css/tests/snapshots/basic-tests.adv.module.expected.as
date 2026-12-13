package
{
import flash.system.Security;
import flash.text.Font;
import mx.core.mx_internal;
import mx.modules.ModuleBase;
import mx.styles.CSSCondition;
import mx.styles.CSSSelector;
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
        
        var conditions:Array;
        var condition:CSSCondition;
        var selector:CSSSelector;
        var style:CSSStyleDeclaration;
        var keys:Array;
        var selectorString:String;
        var effects:Array;
        var addedEffects:Array;

        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "global");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .global
        selectorString = ".global";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('fontFamily', "Tahoma");
        keys.push("fontFamily");
        style.mx_internal::setLocalStyle('fontSize', 11);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('color', 0x222222);
        keys.push("color");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "appTitle");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .appTitle
        selectorString = ".appTitle";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('fontSize', 16);
        keys.push("fontSize");



        styleManager.stylesRoot = null;
        styleManager.initProtoChainRoots();
        unloadGlobal = true;

        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Application", conditions, selector);
        // Application
        selectorString = "Application";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('selectionColor', 0xd0dfe6);
        keys.push("selectionColor");
        style.mx_internal::setLocalStyle('rollOverColor', 0xe6f0f3);
        keys.push("rollOverColor");
        style.mx_internal::setLocalStyle('backgroundColor', 0xffffff);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('fontFamily', "Verdana");
        keys.push("fontFamily");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Panel", conditions, selector);
        // Panel
        selectorString = "Panel";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('cornerRadius', 10);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('marginTop', 0);
        keys.push("marginTop");
        style.mx_internal::setLocalStyle('marginLeft', 0);
        keys.push("marginLeft");
        style.mx_internal::setLocalStyle('marginRight', 0);
        keys.push("marginRight");
        style.mx_internal::setLocalStyle('marginBottom', 0);
        keys.push("marginBottom");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Button", conditions, selector);
        // Button
        selectorString = "Button";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('color', 0xffffff);
        keys.push("color");
        style.mx_internal::setLocalStyle('disabledColor', 0x999999);
        keys.push("disabledColor");
        style.mx_internal::setLocalStyle('textRollOverColor', 0xffffff);
        keys.push("textRollOverColor");
        style.mx_internal::setLocalStyle('fontFamily', "Verdana");
        keys.push("fontFamily");
        style.mx_internal::setLocalStyle('fontSize', 9);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('cornerRadius', 8);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('foo', 42);
        keys.push("foo");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("CheckBox", conditions, selector);
        // CheckBox
        selectorString = "CheckBox";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('color', 0x000000);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontSize', 10);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "normal");
        keys.push("fontWeight");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("RadioButton", conditions, selector);
        // RadioButton
        selectorString = "RadioButton";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('color', 0x000000);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontSize', 10);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "normal");
        keys.push("fontWeight");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DataGrid", conditions, selector);
        // DataGrid
        selectorString = "DataGrid";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('alternatingRowColors', [0xfffcec, 0xfff6e2]);
        keys.push("alternatingRowColors");
        style.mx_internal::setLocalStyle('borderStyle', "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('borderColor', 0xcccccc);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('headerColor', 0xfaeed1);
        keys.push("headerColor");
        style.mx_internal::setLocalStyle('vGridLineColor', 0xcccccc);
        keys.push("vGridLineColor");
        style.mx_internal::setLocalStyle('color', 0x111111);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontSize', 9);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('textIndent', 4);
        keys.push("textIndent");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ComboBox", conditions, selector);
        // ComboBox
        selectorString = "ComboBox";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('color', 0x111111);
        keys.push("color");
        style.mx_internal::setLocalStyle('textRollOverColor', 0x111111);
        keys.push("textRollOverColor");
        style.mx_internal::setLocalStyle('fontSize', 9);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('backgroundColor', 0xfffcec);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('cornerRadius', 7);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('marginLeft', 6);
        keys.push("marginLeft");
        style.mx_internal::setLocalStyle('selectionColor', 0xf5dcb2);
        keys.push("selectionColor");
        style.mx_internal::setLocalStyle('rollOverColor', 0xfaeed1);
        keys.push("rollOverColor");
        if (styleManager.acceptMediaList("(os-platform: \"Android\"), (application-dpi: 160)"))
        {
        style.mx_internal::setLocalStyle('color', 0x111111);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontSize', 9);
        keys.push("fontSize");
        }


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("HSlider", conditions, selector);
        // HSlider
        selectorString = "HSlider";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('tickColor', 0x666666);
        keys.push("tickColor");
        style.mx_internal::setLocalStyle('labelOffset', -3);
        keys.push("labelOffset");
        style.mx_internal::setLocalStyle('tickOffset', -3);
        keys.push("tickOffset");
        style.mx_internal::setLocalStyle('trackHighlight', true);
        keys.push("trackHighlight");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Menu", conditions, selector);
        // Menu
        selectorString = "Menu";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('openDuration', 250);
        keys.push("openDuration");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TextInput", conditions, selector);
        // TextInput
        selectorString = "TextInput";
        style = styleManager.getStyleDeclaration(selectorString);
        if (!style)
        {
            style = new CSSStyleDeclaration(selector, styleManager);
            selectors.push(selectorString);
        }

        keys = overrideMap[selectorString];

        if (keys == null)
        {
            keys = [];
            overrideMap[selectorString] = keys;
        }

        style.mx_internal::setLocalStyle('paddingTop', 5);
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
