 
 
package 
{
 
import mx.core.IFlexModuleFactory;
import mx.core.mx_internal;
import mx.styles.CSSCondition;
import mx.styles.CSSSelector;
import mx.styles.CSSStyleDeclaration;
import mx.styles.IStyleManager2;
import mx.utils.ObjectUtil;
[ExcludeClass]
 
public class GeneratedStyleDef
{
    public static function init(fbs:IFlexModuleFactory):void
    {
        var styleManager:IStyleManager2 = fbs.getImplementation("mx.styles::IStyleManager2") as IStyleManager2;
 
        var conditions:Array = null;
        var condition:CSSCondition = null;
        var selector:CSSSelector = null;
        var style:CSSStyleDeclaration;
        var effects:Array;
 
        var mergedStyle:CSSStyleDeclaration;
 
        //
        // global
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("global", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("global");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.chromeColor = 0x294867;
                this.color = 0xcee7f4;
                this.contentBackgroundColor = 0x39628c;
                this.symbolColor = 0x000000;
                this.rollOverColor = 0x355d89;
                this.selectionColor = 0x294867;
                this.focusColor = 0x333300;
                this.accentColor = 0x6589ad;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // Application
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Application", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("Application");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.backgroundColor = 0x294867;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // Panel
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Panel", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("Panel");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.backgroundColor = 0x294867;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // TitleWindow
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TitleWindow", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("TitleWindow");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.backgroundColor = 0x294867;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // TabNavigator
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TabNavigator", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("TabNavigator");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.backgroundColor = 0x294867;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // SwatchPanel
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SwatchPanel", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("SwatchPanel");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.backgroundColor = 0x294867;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // DataGrid
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DataGrid", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("DataGrid");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.alternatingItemColors = [0x39628c, 0x39628c];
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
        //
        // ToolTip
        //
        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ToolTip", conditions, selector);
        mergedStyle = styleManager.getMergedStyleDeclaration("ToolTip");
        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);
 
        if (style.defaultFactory == null)
        {
            style.defaultFactory = function():void
            {
                this.color = 0x000000;
            };
        }
 
        if (mergedStyle != null && 
            (mergedStyle.defaultFactory == null ||
            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))
        {
            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);
        }
 
    }
}
 
}
