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
        conditions = null;
        selector = new CSSSelector("global", conditions, selector);
        // global
        selectorString = "global";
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
 
        style.mx_internal::setLocalStyle("chromeColor", 0x294867);
        keys.push("chromeColor");
        style.mx_internal::setLocalStyle("color", 0xcee7f4);
        keys.push("color");
        style.mx_internal::setLocalStyle("contentBackgroundColor", 0x39628c);
        keys.push("contentBackgroundColor");
        style.mx_internal::setLocalStyle("symbolColor", 0x000000);
        keys.push("symbolColor");
        style.mx_internal::setLocalStyle("rollOverColor", 0x355d89);
        keys.push("rollOverColor");
        style.mx_internal::setLocalStyle("selectionColor", 0x294867);
        keys.push("selectionColor");
        style.mx_internal::setLocalStyle("focusColor", 0x333300);
        keys.push("focusColor");
        style.mx_internal::setLocalStyle("accentColor", 0x6589ad);
        keys.push("accentColor");
 
 
 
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
 
        style.mx_internal::setLocalStyle("backgroundColor", 0x294867);
        keys.push("backgroundColor");
 
 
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
 
        style.mx_internal::setLocalStyle("backgroundColor", 0x294867);
        keys.push("backgroundColor");
 
 
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TitleWindow", conditions, selector);
        // TitleWindow
        selectorString = "TitleWindow";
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
 
        style.mx_internal::setLocalStyle("backgroundColor", 0x294867);
        keys.push("backgroundColor");
 
 
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TabNavigator", conditions, selector);
        // TabNavigator
        selectorString = "TabNavigator";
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
 
        style.mx_internal::setLocalStyle("backgroundColor", 0x294867);
        keys.push("backgroundColor");
 
 
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SwatchPanel", conditions, selector);
        // SwatchPanel
        selectorString = "SwatchPanel";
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
 
        style.mx_internal::setLocalStyle("backgroundColor", 0x294867);
        keys.push("backgroundColor");
 
 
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
 
        style.mx_internal::setLocalStyle("alternatingItemColors", [0x39628c, 0x39628c]);
        keys.push("alternatingItemColors");
 
 
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ToolTip", conditions, selector);
        // ToolTip
        selectorString = "ToolTip";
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
 
        style.mx_internal::setLocalStyle("color", 0x000000);
        keys.push("color");
 
 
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
