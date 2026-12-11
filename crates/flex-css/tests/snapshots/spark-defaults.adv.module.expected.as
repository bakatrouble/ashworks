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


import spark.skins.spark.ApplicationSkin;
import spark.skins.spark.BorderContainerSkin;
import spark.skins.spark.ButtonSkin;
import spark.skins.spark.DefaultButtonSkin;
import spark.skins.spark.ButtonBarSkin;
import spark.skins.spark.BusyIndicatorSkin;
import spark.skins.spark.CalloutSkin;
import spark.skins.spark.CheckBoxSkin;
import spark.skins.spark.ComboBoxSkin;
import spark.components.gridClasses.DataGridDragProxy;
import spark.skins.spark.ListDropIndicator;
import spark.skins.spark.DataGridSkin;
import spark.skins.spark.DropDownListSkin;
import spark.skins.spark.FormSkin;
import spark.skins.spark.FormHeadingSkin;
import spark.skins.spark.FormItemSkin;
import spark.skins.spark.HScrollBarSkin;
import spark.skins.spark.HSliderSkin;
import spark.skins.spark.ImageSkin;
import spark.skins.spark.ListSkin;
import spark.components.supportClasses.ListItemDragProxy;
import spark.skins.spark.mediaClasses.normal.MuteButtonSkin;
import spark.skins.spark.NumericStepperSkin;
import spark.skins.spark.PanelSkin;
import spark.skins.spark.RadioButtonSkin;
import spark.skins.spark.ScrollerSkin;
import spark.skins.spark.mediaClasses.normal.ScrubBarSkin;
import spark.skins.spark.SkinnableDataContainerSkin;
import spark.skins.spark.ErrorSkin;
import spark.skins.spark.FocusSkin;
import spark.skins.spark.SkinnableContainerSkin;
import spark.skins.spark.SkinnablePopUpContainerSkin;
import spark.skins.spark.SpinnerSkin;
import spark.skins.spark.TabBarSkin;
import spark.skins.spark.TextAreaSkin;
import spark.skins.spark.TextInputSkin;
import spark.skins.spark.TitleWindowSkin;
import spark.skins.spark.ToggleButtonSkin;
import spark.skins.spark.VideoPlayerSkin;
import spark.skins.spark.mediaClasses.normal.VolumeBarSkin;
import spark.skins.spark.VScrollBarSkin;
import spark.skins.spark.VSliderSkin;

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
    
    [Embed(source='Assets.swf', symbol='cursorStretch')]
    private static var _embed_css_0:Class;
    [Embed(source='assets/ErrorIndicator.png')]
    private static var _embed_css_1:Class;
    [Embed(source='assets/RequiredIndicator.png')]
    private static var _embed_css_2:Class;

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

        style.mx_internal::setLocalStyle('backgroundColor', 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ApplicationSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("BorderContainer", conditions, selector);
        // BorderContainer
        selectorString = "BorderContainer";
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

        style.mx_internal::setLocalStyle('backgroundColor', 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('borderStyle', "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('cornerRadius', 0);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.BorderContainerSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ButtonSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "emphasized");
        conditions.push(condition);
        selector = new CSSSelector("Button", conditions, selector);
        // Button.emphasized
        selectorString = "Button.emphasized";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.DefaultButtonSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ButtonBar", conditions, selector);
        // ButtonBar
        selectorString = "ButtonBar";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ButtonBarSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("BusyIndicator", conditions, selector);
        // BusyIndicator
        selectorString = "BusyIndicator";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.BusyIndicatorSkin"));
        keys.push("skinClass");
        style.mx_internal::setLocalStyle('rotationInterval', 30);
        keys.push("rotationInterval");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Callout", conditions, selector);
        // Callout
        selectorString = "Callout";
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

        style.mx_internal::setLocalStyle('backgroundColor', 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('contentBackgroundAppearance', "flat");
        keys.push("contentBackgroundAppearance");
        style.mx_internal::setLocalStyle('contentBackgroundColor', 0xFFFFFF);
        keys.push("contentBackgroundColor");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.CalloutSkin"));
        keys.push("skinClass");
        style.mx_internal::setLocalStyle('borderColor', 0x3D3D3D);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('borderThickness', 1);
        keys.push("borderThickness");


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

        style.mx_internal::setLocalStyle('gap', 5);
        keys.push("gap");
        style.mx_internal::setLocalStyle('labelPlacement', "right");
        keys.push("labelPlacement");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.CheckBoxSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('paddingBottom', 3);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 3);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 3);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 5);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ComboBoxSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('dragIndicatorClass', ClassReference("spark.components.gridClasses.DataGridDragProxy"));
        keys.push("dragIndicatorClass");
        style.mx_internal::setLocalStyle('dropIndicatorSkin', ClassReference("spark.skins.spark.ListDropIndicator"));
        keys.push("dropIndicatorSkin");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.DataGridSkin"));
        keys.push("skinClass");
        style.mx_internal::setLocalStyle('stretchCursor', Embed(source = "Assets.swf", symbol = "cursorStretch"));
        keys.push("stretchCursor");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DropDownList", conditions, selector);
        // DropDownList
        selectorString = "DropDownList";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.DropDownListSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Form", conditions, selector);
        // Form
        selectorString = "Form";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.FormSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("FormHeading", conditions, selector);
        // FormHeading
        selectorString = "FormHeading";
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

        style.mx_internal::setLocalStyle('fontSize', 15);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.FormHeadingSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("FormItem", conditions, selector);
        // FormItem
        selectorString = "FormItem";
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

        style.mx_internal::setLocalStyle('errorIndicatorSource', Embed(source = "assets/ErrorIndicator.png"));
        keys.push("errorIndicatorSource");
        style.mx_internal::setLocalStyle('requiredIndicatorSource', Embed(source = "assets/RequiredIndicator.png"));
        keys.push("requiredIndicatorSource");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.FormItemSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("GridColumnHeaderGroup", conditions, selector);
        // GridColumnHeaderGroup
        selectorString = "GridColumnHeaderGroup";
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

        style.mx_internal::setLocalStyle('separatorAffordance', 5);
        keys.push("separatorAffordance");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("HScrollBar", conditions, selector);
        // HScrollBar
        selectorString = "HScrollBar";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.HScrollBarSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.HSliderSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Image", conditions, selector);
        // Image
        selectorString = "Image";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ImageSkin"));
        keys.push("skinClass");
        style.mx_internal::setLocalStyle('enableLoadingState', false);
        keys.push("enableLoadingState");
        style.mx_internal::setLocalStyle('showErrorSkin', false);
        keys.push("showErrorSkin");
        style.mx_internal::setLocalStyle('smoothingQuality', "default");
        keys.push("smoothingQuality");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("List", conditions, selector);
        // List
        selectorString = "List";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ListSkin"));
        keys.push("skinClass");
        style.mx_internal::setLocalStyle('dragIndicatorClass', ClassReference("spark.components.supportClasses.ListItemDragProxy"));
        keys.push("dragIndicatorClass");
        style.mx_internal::setLocalStyle('dropIndicatorSkin', ClassReference("spark.skins.spark.ListDropIndicator"));
        keys.push("dropIndicatorSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("MuteButton", conditions, selector);
        // MuteButton
        selectorString = "MuteButton";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.mediaClasses.normal.MuteButtonSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("NumericStepper", conditions, selector);
        // NumericStepper
        selectorString = "NumericStepper";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.NumericStepperSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('backgroundColor', 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.PanelSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.RadioButtonSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("RichEditableText", conditions, selector);
        // RichEditableText
        selectorString = "RichEditableText";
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

        style.mx_internal::setLocalStyle('layoutDirection', "ltr");
        keys.push("layoutDirection");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Scroller", conditions, selector);
        // Scroller
        selectorString = "Scroller";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ScrollerSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ScrubBar", conditions, selector);
        // ScrubBar
        selectorString = "ScrubBar";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.mediaClasses.normal.ScrubBarSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SkinnableDataContainer", conditions, selector);
        // SkinnableDataContainer
        selectorString = "SkinnableDataContainer";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.SkinnableDataContainerSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SkinnableComponent", conditions, selector);
        // SkinnableComponent
        selectorString = "SkinnableComponent";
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

        style.mx_internal::setLocalStyle('errorSkin', ClassReference("spark.skins.spark.ErrorSkin"));
        keys.push("errorSkin");
        style.mx_internal::setLocalStyle('focusSkin', ClassReference("spark.skins.spark.FocusSkin"));
        keys.push("focusSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SkinnableContainer", conditions, selector);
        // SkinnableContainer
        selectorString = "SkinnableContainer";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.SkinnableContainerSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SkinnablePopUpContainer", conditions, selector);
        // SkinnablePopUpContainer
        selectorString = "SkinnablePopUpContainer";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.SkinnablePopUpContainerSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("pseudo", "normalWithPrompt");
        conditions.push(condition);
        selector = new CSSSelector("SkinnableTextBase", conditions, selector);
        // SkinnableTextBase:normalWithPrompt
        selectorString = "SkinnableTextBase:normalWithPrompt";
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

        style.mx_internal::setLocalStyle('color', 0xBABABA);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontStyle', "italic");
        keys.push("fontStyle");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("pseudo", "disabledWithPrompt");
        conditions.push(condition);
        selector = new CSSSelector("SkinnableTextBase", conditions, selector);
        // SkinnableTextBase:disabledWithPrompt
        selectorString = "SkinnableTextBase:disabledWithPrompt";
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

        style.mx_internal::setLocalStyle('color', 0xBABABA);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontStyle', "italic");
        keys.push("fontStyle");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Spinner", conditions, selector);
        // Spinner
        selectorString = "Spinner";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.SpinnerSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TabBar", conditions, selector);
        // TabBar
        selectorString = "TabBar";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.TabBarSkin"));
        keys.push("skinClass");
        style.mx_internal::setLocalStyle('cornerRadius', 4);
        keys.push("cornerRadius");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TextBase", conditions, selector);
        // TextBase
        selectorString = "TextBase";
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

        style.mx_internal::setLocalStyle('layoutDirection', "ltr");
        keys.push("layoutDirection");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TextArea", conditions, selector);
        // TextArea
        selectorString = "TextArea";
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

        style.mx_internal::setLocalStyle('paddingBottom', 3);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 3);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 3);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 5);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.TextAreaSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('paddingBottom', 3);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 3);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 3);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 5);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.TextInputSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.TitleWindowSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ToggleButton", conditions, selector);
        // ToggleButton
        selectorString = "ToggleButton";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.ToggleButtonSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VideoDisplay", conditions, selector);
        // VideoDisplay
        selectorString = "VideoDisplay";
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

        style.mx_internal::setLocalStyle('layoutDirection', "ltr");
        keys.push("layoutDirection");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VideoPlayer", conditions, selector);
        // VideoPlayer
        selectorString = "VideoPlayer";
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

        style.mx_internal::setLocalStyle('layoutDirection', "ltr");
        keys.push("layoutDirection");
        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.VideoPlayerSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VolumeBar", conditions, selector);
        // VolumeBar
        selectorString = "VolumeBar";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.mediaClasses.normal.VolumeBarSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VScrollBar", conditions, selector);
        // VScrollBar
        selectorString = "VScrollBar";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.VScrollBarSkin"));
        keys.push("skinClass");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VSlider", conditions, selector);
        // VSlider
        selectorString = "VSlider";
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

        style.mx_internal::setLocalStyle('skinClass', ClassReference("spark.skins.spark.VSliderSkin"));
        keys.push("skinClass");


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

        style.mx_internal::setLocalStyle('softKeyboardEffectDuration', 150);
        keys.push("softKeyboardEffectDuration");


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
