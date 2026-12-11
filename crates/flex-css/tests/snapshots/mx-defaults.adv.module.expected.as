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


import mx.skins.spark.BorderSkin;
import mx.skins.spark.AccordionHeaderSkin;
import mx.skins.halo.HaloBorder;
import mx.skins.spark.ButtonSkin;
import mx.skins.spark.DefaultButtonSkin;
import mx.skins.spark.ButtonBarFirstButtonSkin;
import mx.skins.spark.ButtonBarLastButtonSkin;
import mx.skins.spark.ButtonBarMiddleButtonSkin;
import mx.skins.spark.CheckBoxSkin;
import mx.skins.spark.ColorPickerSkin;
import mx.skins.spark.EditableComboBoxSkin;
import mx.skins.spark.ComboBoxSkin;
import mx.skins.spark.ContainerBorderSkin;
import mx.skins.halo.DataGridColumnDropIndicator;
import mx.skins.halo.DataGridColumnResizeSkin;
import mx.skins.spark.DataGridHeaderBackgroundSkin;
import mx.skins.spark.DataGridHeaderSeparatorSkin;
import mx.skins.spark.DataGridSortArrow;
import mx.skins.spark.DateChooserNextMonthSkin;
import mx.skins.spark.DateChooserNextYearSkin;
import mx.skins.spark.DateChooserPrevMonthSkin;
import mx.skins.spark.DateChooserPrevYearSkin;
import mx.skins.spark.DateChooserRollOverIndicatorSkin;
import mx.skins.spark.DateChooserSelectionIndicatorSkin;
import mx.skins.spark.DateChooserTodayIndicatorSkin;
import mx.skins.halo.DefaultDragImage;
import mx.skins.spark.LinkButtonSkin;
import mx.skins.halo.LinkSeparator;
import mx.skins.halo.ListDropIndicator;
import mx.skins.spark.MenuArrowDisabled;
import mx.skins.spark.MenuArrow;
import mx.skins.spark.MenuCheckDisabled;
import mx.skins.spark.MenuCheck;
import mx.skins.spark.MenuRadioDisabled;
import mx.skins.spark.MenuRadio;
import mx.skins.spark.MenuSeparatorSkin;
import mx.skins.spark.MenuItemSkin;
import mx.skins.spark.StepperDecrButtonSkin;
import mx.skins.spark.StepperIncrButtonSkin;
import mx.skins.spark.PanelBorderSkin;
import mx.core.UIComponent;
import mx.skins.halo.PopUpIcon;
import mx.skins.spark.PopUpButtonSkin;
import mx.skins.halo.PopUpMenuIcon;
import mx.skins.halo.DataGridHeaderSeparator;
import mx.skins.spark.ProgressBarSkin;
import mx.skins.spark.ProgressIndeterminateSkin;
import mx.skins.spark.ProgressMaskSkin;
import mx.skins.spark.ProgressBarTrackSkin;
import mx.skins.spark.RadioButtonSkin;
import mx.skins.spark.ScrollBarDownButtonSkin;
import mx.skins.spark.ScrollBarThumbSkin;
import mx.skins.spark.ScrollBarTrackSkin;
import mx.skins.spark.ScrollBarUpButtonSkin;
import mx.skins.spark.SliderThumbSkin;
import mx.skins.spark.SliderTrackHighlightSkin;
import mx.skins.spark.SliderTrackSkin;
import mx.skins.halo.BrokenImageBorderSkin;
import mx.skins.spark.TabSkin;
import mx.skins.spark.TextInputBorderSkin;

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
    [Embed(source='assets/CalendarIcon.png')]
    private static var _embed_css_1:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.BoxDividerSkin')]
    private static var _embed_css_2:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.cursor.HBoxDivider')]
    private static var _embed_css_3:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.cursor.VBoxDivider')]
    private static var _embed_css_4:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.cursor.DragCopy')]
    private static var _embed_css_5:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.cursor.DragLink')]
    private static var _embed_css_6:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.cursor.DragMove')]
    private static var _embed_css_7:Class;
    [Embed(source='Assets.swf', symbol='mx.skins.cursor.DragReject')]
    private static var _embed_css_8:Class;
    [Embed(source='Assets.swf', symbol='mx.containers.FormItem.Required')]
    private static var _embed_css_9:Class;
    [Embed(source='Assets.swf', symbol='__brokenImage')]
    private static var _embed_css_10:Class;
    [Embed(source='Assets.swf', symbol='CloseButtonDisabled')]
    private static var _embed_css_11:Class;
    [Embed(source='Assets.swf', symbol='CloseButtonDown')]
    private static var _embed_css_12:Class;
    [Embed(source='Assets.swf', symbol='CloseButtonOver')]
    private static var _embed_css_13:Class;
    [Embed(source='Assets.swf', symbol='CloseButtonUp')]
    private static var _embed_css_14:Class;
    [Embed(source='Assets.swf', symbol='TreeNodeIcon')]
    private static var _embed_css_15:Class;
    [Embed(source='Assets.swf', symbol='TreeDisclosureClosed')]
    private static var _embed_css_16:Class;
    [Embed(source='Assets.swf', symbol='TreeDisclosureOpen')]
    private static var _embed_css_17:Class;
    [Embed(source='Assets.swf', symbol='TreeFolderClosed')]
    private static var _embed_css_18:Class;
    [Embed(source='Assets.swf', symbol='TreeFolderOpen')]
    private static var _embed_css_19:Class;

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
        selector = new CSSSelector("Accordion", conditions, selector);
        // Accordion
        selectorString = "Accordion";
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
        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.BorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('borderStyle', "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('paddingBottom', -1);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', -1);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', -1);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', -1);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('verticalGap', -1);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("AccordionHeader", conditions, selector);
        // AccordionHeader
        selectorString = "AccordionHeader";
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

        style.mx_internal::setLocalStyle('disabledSkin', ClassReference(null));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downSkin', ClassReference(null));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('horizontalGap', 2);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('overSkin', ClassReference(null));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('paddingLeft', 5);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 5);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingBottom', 0);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingTop', 0);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('selectedDisabledSkin', ClassReference(null));
        keys.push("selectedDisabledSkin");
        style.mx_internal::setLocalStyle('selectedDownSkin', ClassReference(null));
        keys.push("selectedDownSkin");
        style.mx_internal::setLocalStyle('selectedOverSkin', ClassReference(null));
        keys.push("selectedOverSkin");
        style.mx_internal::setLocalStyle('selectedUpSkin', ClassReference(null));
        keys.push("selectedUpSkin");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.AccordionHeaderSkin"));
        keys.push("skin");
        style.mx_internal::setLocalStyle('textAlign', "start");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('upSkin', ClassReference(null));
        keys.push("upSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Alert", conditions, selector);
        // Alert
        selectorString = "Alert";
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

        style.mx_internal::setLocalStyle('paddingBottom', 10);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 10);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 10);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 2);
        keys.push("paddingTop");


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
        style.mx_internal::setLocalStyle('horizontalAlign', "center");
        keys.push("horizontalAlign");
        style.mx_internal::setLocalStyle('paddingBottom', 24);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 24);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 24);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 24);
        keys.push("paddingTop");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ApplicationControlBar", conditions, selector);
        // ApplicationControlBar
        selectorString = "ApplicationControlBar";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.halo.HaloBorder"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('cornerRadius', 5);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('fillAlphas', [0, 0]);
        keys.push("fillAlphas");
        style.mx_internal::setLocalStyle('fillColors', [0xFFFFFF, 0xFFFFFF]);
        keys.push("fillColors");
        style.mx_internal::setLocalStyle('paddingBottom', 4);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 8);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 8);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 5);
        keys.push("paddingTop");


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

        style.mx_internal::setLocalStyle('horizontalGap', 2);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('labelVerticalOffset', 1);
        keys.push("labelVerticalOffset");
        style.mx_internal::setLocalStyle('paddingLeft', 6);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 6);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.ButtonSkin"));
        keys.push("skin");
        style.mx_internal::setLocalStyle('emphasizedSkin', ClassReference("mx.skins.spark.DefaultButtonSkin"));
        keys.push("emphasizedSkin");
        style.mx_internal::setLocalStyle('verticalGap', 2);
        keys.push("verticalGap");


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

        style.mx_internal::setLocalStyle('firstButtonStyleName', "buttonBarFirstButtonStyle");
        keys.push("firstButtonStyleName");
        style.mx_internal::setLocalStyle('horizontalAlign', "center");
        keys.push("horizontalAlign");
        style.mx_internal::setLocalStyle('horizontalGap', -1);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('lastButtonStyleName', "buttonBarLastButtonStyle");
        keys.push("lastButtonStyleName");
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('verticalAlign', "middle");
        keys.push("verticalAlign");
        style.mx_internal::setLocalStyle('verticalGap', 0);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "buttonBarFirstButtonStyle");
        conditions.push(condition);
        selector = new CSSSelector("ButtonBarButton", conditions, selector);
        // ButtonBarButton.buttonBarFirstButtonStyle
        selectorString = "ButtonBarButton.buttonBarFirstButtonStyle";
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

        style.mx_internal::setLocalStyle('focusRoundedCorners', "tl bl");
        keys.push("focusRoundedCorners");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.ButtonBarFirstButtonSkin"));
        keys.push("skin");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "buttonBarLastButtonStyle");
        conditions.push(condition);
        selector = new CSSSelector("ButtonBarButton", conditions, selector);
        // ButtonBarButton.buttonBarLastButtonStyle
        selectorString = "ButtonBarButton.buttonBarLastButtonStyle";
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

        style.mx_internal::setLocalStyle('focusRoundedCorners', "tr br");
        keys.push("focusRoundedCorners");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.ButtonBarLastButtonSkin"));
        keys.push("skin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ButtonBarButton", conditions, selector);
        // ButtonBarButton
        selectorString = "ButtonBarButton";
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

        style.mx_internal::setLocalStyle('disabledSkin', ClassReference(null));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downSkin', ClassReference(null));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('horizontalGap', 1);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('overSkin', ClassReference(null));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('selectedDisabledSkin', ClassReference(null));
        keys.push("selectedDisabledSkin");
        style.mx_internal::setLocalStyle('selectedDownSkin', ClassReference(null));
        keys.push("selectedDownSkin");
        style.mx_internal::setLocalStyle('selectedOverSkin', ClassReference(null));
        keys.push("selectedOverSkin");
        style.mx_internal::setLocalStyle('selectedUpSkin', ClassReference(null));
        keys.push("selectedUpSkin");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.ButtonBarMiddleButtonSkin"));
        keys.push("skin");
        style.mx_internal::setLocalStyle('upSkin', ClassReference(null));
        keys.push("upSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("CalendarLayout", conditions, selector);
        // CalendarLayout
        selectorString = "CalendarLayout";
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

        style.mx_internal::setLocalStyle('horizontalGap', 7);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('paddingBottom', 10);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 6);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 6);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 6);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('todayColor', 0x818181);
        keys.push("todayColor");
        style.mx_internal::setLocalStyle('verticalGap', 6);
        keys.push("verticalGap");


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

        style.mx_internal::setLocalStyle('disabledIcon', ClassReference(null));
        keys.push("disabledIcon");
        style.mx_internal::setLocalStyle('disabledSkin', ClassReference(null));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downIcon', ClassReference(null));
        keys.push("downIcon");
        style.mx_internal::setLocalStyle('downSkin', ClassReference(null));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('fontWeight', "normal");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('horizontalGap', 3);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('icon', ClassReference("mx.skins.spark.CheckBoxSkin"));
        keys.push("icon");
        style.mx_internal::setLocalStyle('labelVerticalOffset', 1);
        keys.push("labelVerticalOffset");
        style.mx_internal::setLocalStyle('overIcon', ClassReference(null));
        keys.push("overIcon");
        style.mx_internal::setLocalStyle('overSkin', ClassReference(null));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('paddingBottom', -1);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 0);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', -1);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('selectedDisabledIcon', ClassReference(null));
        keys.push("selectedDisabledIcon");
        style.mx_internal::setLocalStyle('selectedDisabledSkin', ClassReference(null));
        keys.push("selectedDisabledSkin");
        style.mx_internal::setLocalStyle('selectedDownIcon', ClassReference(null));
        keys.push("selectedDownIcon");
        style.mx_internal::setLocalStyle('selectedDownSkin', ClassReference(null));
        keys.push("selectedDownSkin");
        style.mx_internal::setLocalStyle('selectedOverIcon', ClassReference(null));
        keys.push("selectedOverIcon");
        style.mx_internal::setLocalStyle('selectedOverSkin', ClassReference(null));
        keys.push("selectedOverSkin");
        style.mx_internal::setLocalStyle('selectedUpIcon', ClassReference(null));
        keys.push("selectedUpIcon");
        style.mx_internal::setLocalStyle('selectedUpSkin', ClassReference(null));
        keys.push("selectedUpSkin");
        style.mx_internal::setLocalStyle('skin', ClassReference(null));
        keys.push("skin");
        style.mx_internal::setLocalStyle('textAlign', "start");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('upIcon', ClassReference(null));
        keys.push("upIcon");
        style.mx_internal::setLocalStyle('upSkin', ClassReference(null));
        keys.push("upSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ColorPicker", conditions, selector);
        // ColorPicker
        selectorString = "ColorPicker";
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

        style.mx_internal::setLocalStyle('fontSize', 11);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.ColorPickerSkin"));
        keys.push("skin");
        style.mx_internal::setLocalStyle('swatchBorderSize', 0);
        keys.push("swatchBorderSize");
        style.mx_internal::setLocalStyle('verticalGap', 0);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ComboBase", conditions, selector);
        // ComboBase
        selectorString = "ComboBase";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.BorderSkin"));
        keys.push("borderSkin");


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

        style.mx_internal::setLocalStyle('arrowButtonWidth', 18);
        keys.push("arrowButtonWidth");
        style.mx_internal::setLocalStyle('dropdownStyleName', "comboDropdown");
        keys.push("dropdownStyleName");
        style.mx_internal::setLocalStyle('editableSkin', ClassReference("mx.skins.spark.EditableComboBoxSkin"));
        keys.push("editableSkin");
        style.mx_internal::setLocalStyle('leading', 0);
        keys.push("leading");
        style.mx_internal::setLocalStyle('paddingBottom', -2);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 5);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 5);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', -1);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.ComboBoxSkin"));
        keys.push("skin");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "comboDropdown");
        conditions.push(condition);
        selector = new CSSSelector("List", conditions, selector);
        // List.comboDropdown
        selectorString = "List.comboDropdown";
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

        style.mx_internal::setLocalStyle('fontWeight', "normal");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('leading', 0);
        keys.push("leading");
        style.mx_internal::setLocalStyle('paddingLeft', 5);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 5);
        keys.push("paddingRight");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Container", conditions, selector);
        // Container
        selectorString = "Container";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.ContainerBorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('borderStyle', "none");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('cornerRadius', 0);
        keys.push("cornerRadius");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ControlBar", conditions, selector);
        // ControlBar
        selectorString = "ControlBar";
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

        style.mx_internal::setLocalStyle('borderStyle', "none");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('disabledOverlayAlpha', 0);
        keys.push("disabledOverlayAlpha");
        style.mx_internal::setLocalStyle('paddingBottom', 11);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 11);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 11);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 11);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('verticalAlign', "middle");
        keys.push("verticalAlign");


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

        style.mx_internal::setLocalStyle('alternatingItemColors', [0xEFF3FA, 0xFFFFFF]);
        keys.push("alternatingItemColors");
        style.mx_internal::setLocalStyle('columnDropIndicatorSkin', ClassReference("mx.skins.halo.DataGridColumnDropIndicator"));
        keys.push("columnDropIndicatorSkin");
        style.mx_internal::setLocalStyle('columnResizeSkin', ClassReference("mx.skins.halo.DataGridColumnResizeSkin"));
        keys.push("columnResizeSkin");
        style.mx_internal::setLocalStyle('headerDragProxyStyleName', "headerDragProxyStyle");
        keys.push("headerDragProxyStyleName");
        style.mx_internal::setLocalStyle('headerBackgroundSkin', ClassReference("mx.skins.spark.DataGridHeaderBackgroundSkin"));
        keys.push("headerBackgroundSkin");
        style.mx_internal::setLocalStyle('headerSeparatorSkin', ClassReference("mx.skins.spark.DataGridHeaderSeparatorSkin"));
        keys.push("headerSeparatorSkin");
        style.mx_internal::setLocalStyle('sortArrowSkin', ClassReference("mx.skins.spark.DataGridSortArrow"));
        keys.push("sortArrowSkin");
        style.mx_internal::setLocalStyle('stretchCursor', Embed(source = "Assets.swf", symbol = "cursorStretch"));
        keys.push("stretchCursor");
        style.mx_internal::setLocalStyle('verticalGridLineColor', 0x696969);
        keys.push("verticalGridLineColor");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DataGridItemRenderer", conditions, selector);
        // DataGridItemRenderer
        selectorString = "DataGridItemRenderer";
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

        style.mx_internal::setLocalStyle('paddingLeft', 5);
        keys.push("paddingLeft");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DateChooser", conditions, selector);
        // DateChooser
        selectorString = "DateChooser";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.BorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('cornerRadius', 0);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('nextMonthSkin', ClassReference("mx.skins.spark.DateChooserNextMonthSkin"));
        keys.push("nextMonthSkin");
        style.mx_internal::setLocalStyle('nextYearSkin', ClassReference("mx.skins.spark.DateChooserNextYearSkin"));
        keys.push("nextYearSkin");
        style.mx_internal::setLocalStyle('prevMonthSkin', ClassReference("mx.skins.spark.DateChooserPrevMonthSkin"));
        keys.push("prevMonthSkin");
        style.mx_internal::setLocalStyle('prevYearSkin', ClassReference("mx.skins.spark.DateChooserPrevYearSkin"));
        keys.push("prevYearSkin");
        style.mx_internal::setLocalStyle('rollOverIndicatorSkin', ClassReference("mx.skins.spark.DateChooserRollOverIndicatorSkin"));
        keys.push("rollOverIndicatorSkin");
        style.mx_internal::setLocalStyle('selectionIndicatorSkin', ClassReference("mx.skins.spark.DateChooserSelectionIndicatorSkin"));
        keys.push("selectionIndicatorSkin");
        style.mx_internal::setLocalStyle('todayIndicatorSkin', ClassReference("mx.skins.spark.DateChooserTodayIndicatorSkin"));
        keys.push("todayIndicatorSkin");
        style.mx_internal::setLocalStyle('todayColor', 0xC6D0DB);
        keys.push("todayColor");
        style.mx_internal::setLocalStyle('todayStyleName', "todayStyle");
        keys.push("todayStyleName");
        style.mx_internal::setLocalStyle('weekDayStyleName', "weekDayStyle");
        keys.push("weekDayStyleName");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DateField", conditions, selector);
        // DateField
        selectorString = "DateField";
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

        style.mx_internal::setLocalStyle('cornerRadius', 0);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('dateChooserStyleName', "dateFieldPopup");
        keys.push("dateChooserStyleName");
        style.mx_internal::setLocalStyle('disabledSkin', Embed(source = "assets/CalendarIcon.png"));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downSkin', Embed(source = "assets/CalendarIcon.png"));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('overSkin', Embed(source = "assets/CalendarIcon.png"));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('upSkin', Embed(source = "assets/CalendarIcon.png"));
        keys.push("upSkin");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "dateFieldPopup");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .dateFieldPopup
        selectorString = ".dateFieldPopup";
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
        style.mx_internal::setLocalStyle('borderThickness', 1);
        keys.push("borderThickness");
        style.mx_internal::setLocalStyle('dropShadowVisible', true);
        keys.push("dropShadowVisible");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "errorTip");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .errorTip
        selectorString = ".errorTip";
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

        style.mx_internal::setLocalStyle('borderColor', 0xCE2929);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('borderStyle', "errorTipRight");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('color', 0xFFFFFF);
        keys.push("color");
        style.mx_internal::setLocalStyle('fontSize', 10);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('shadowColor', 0x000000);
        keys.push("shadowColor");
        style.mx_internal::setLocalStyle('paddingBottom', 4);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 4);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 4);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 4);
        keys.push("paddingTop");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "headerDragProxyStyle");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .headerDragProxyStyle
        selectorString = ".headerDragProxyStyle";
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


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "swatchPanelTextField");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .swatchPanelTextField
        selectorString = ".swatchPanelTextField";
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
        style.mx_internal::setLocalStyle('borderCapColor', 0x919999);
        keys.push("borderCapColor");
        style.mx_internal::setLocalStyle('borderColor', 0xD5DDDD);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('borderStyle', "inset");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('buttonColor', 0x6F7777);
        keys.push("buttonColor");
        style.mx_internal::setLocalStyle('highlightColor', 0xC4CCCC);
        keys.push("highlightColor");
        style.mx_internal::setLocalStyle('paddingLeft', 5);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 5);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('shadowCapColor', 0xD5DDDD);
        keys.push("shadowCapColor");
        style.mx_internal::setLocalStyle('shadowColor', 0xD5DDDD);
        keys.push("shadowColor");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "todayStyle");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .todayStyle
        selectorString = ".todayStyle";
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

        style.mx_internal::setLocalStyle('color', 0);
        keys.push("color");
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "weekDayStyle");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .weekDayStyle
        selectorString = ".weekDayStyle";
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
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "windowStatus");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .windowStatus
        selectorString = ".windowStatus";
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

        style.mx_internal::setLocalStyle('color', 0x666666);
        keys.push("color");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "windowStyles");
        conditions.push(condition);
        selector = new CSSSelector("", conditions, selector);
        // .windowStyles
        selectorString = ".windowStyles";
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


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DividedBox", conditions, selector);
        // DividedBox
        selectorString = "DividedBox";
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

        style.mx_internal::setLocalStyle('dividerAffordance', 6);
        keys.push("dividerAffordance");
        style.mx_internal::setLocalStyle('dividerAlpha', 0.75);
        keys.push("dividerAlpha");
        style.mx_internal::setLocalStyle('dividerColor', 0x6F7777);
        keys.push("dividerColor");
        style.mx_internal::setLocalStyle('dividerSkin', Embed(source = "Assets.swf", symbol = "mx.skins.BoxDividerSkin"));
        keys.push("dividerSkin");
        style.mx_internal::setLocalStyle('dividerThickness', 3);
        keys.push("dividerThickness");
        style.mx_internal::setLocalStyle('horizontalDividerCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.HBoxDivider"));
        keys.push("horizontalDividerCursor");
        style.mx_internal::setLocalStyle('horizontalGap', 10);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('verticalDividerCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.VBoxDivider"));
        keys.push("verticalDividerCursor");
        style.mx_internal::setLocalStyle('verticalGap', 10);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("DragManager", conditions, selector);
        // DragManager
        selectorString = "DragManager";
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

        style.mx_internal::setLocalStyle('copyCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.DragCopy"));
        keys.push("copyCursor");
        style.mx_internal::setLocalStyle('defaultDragImageSkin', ClassReference("mx.skins.halo.DefaultDragImage"));
        keys.push("defaultDragImageSkin");
        style.mx_internal::setLocalStyle('linkCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.DragLink"));
        keys.push("linkCursor");
        style.mx_internal::setLocalStyle('moveCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.DragMove"));
        keys.push("moveCursor");
        style.mx_internal::setLocalStyle('rejectCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.DragReject"));
        keys.push("rejectCursor");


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

        style.mx_internal::setLocalStyle('paddingBottom', 16);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 16);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 16);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 16);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('verticalGap', 6);
        keys.push("verticalGap");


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

        style.mx_internal::setLocalStyle('fontSize', 12);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");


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

        style.mx_internal::setLocalStyle('indicatorSkin', Embed(source = "Assets.swf", symbol = "mx.containers.FormItem.Required"));
        keys.push("indicatorSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("FormItemLabel", conditions, selector);
        // FormItemLabel
        selectorString = "FormItemLabel";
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

        style.mx_internal::setLocalStyle('textAlign', "right");
        keys.push("textAlign");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("HDividedBox", conditions, selector);
        // HDividedBox
        selectorString = "HDividedBox";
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

        style.mx_internal::setLocalStyle('dividerAffordance', 6);
        keys.push("dividerAffordance");
        style.mx_internal::setLocalStyle('dividerAlpha', 0.75);
        keys.push("dividerAlpha");
        style.mx_internal::setLocalStyle('dividerColor', 0x6F7777);
        keys.push("dividerColor");
        style.mx_internal::setLocalStyle('dividerSkin', Embed(source = "Assets.swf", symbol = "mx.skins.BoxDividerSkin"));
        keys.push("dividerSkin");
        style.mx_internal::setLocalStyle('dividerThickness', 3);
        keys.push("dividerThickness");
        style.mx_internal::setLocalStyle('horizontalDividerCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.HBoxDivider"));
        keys.push("horizontalDividerCursor");
        style.mx_internal::setLocalStyle('horizontalGap', 10);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('verticalDividerCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.VBoxDivider"));
        keys.push("verticalDividerCursor");
        style.mx_internal::setLocalStyle('verticalGap', 10);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("HorizontalList", conditions, selector);
        // HorizontalList
        selectorString = "HorizontalList";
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

        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("HRule", conditions, selector);
        // HRule
        selectorString = "HRule";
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

        style.mx_internal::setLocalStyle('strokeColor', 0xC4CCCC);
        keys.push("strokeColor");
        style.mx_internal::setLocalStyle('strokeWidth', 2);
        keys.push("strokeWidth");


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

        style.mx_internal::setLocalStyle('dataTipPlacement', "top");
        keys.push("dataTipPlacement");
        style.mx_internal::setLocalStyle('tickLength', 4);
        keys.push("tickLength");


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

        style.mx_internal::setLocalStyle('layoutDirection', "ltr");
        keys.push("layoutDirection");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("LinkButton", conditions, selector);
        // LinkButton
        selectorString = "LinkButton";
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

        style.mx_internal::setLocalStyle('disabledSkin', ClassReference(null));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downSkin', ClassReference(null));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('overSkin', ClassReference(null));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('paddingLeft', 7);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 7);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('selectedDisabledSkin', ClassReference(null));
        keys.push("selectedDisabledSkin");
        style.mx_internal::setLocalStyle('selectedDownSkin', ClassReference(null));
        keys.push("selectedDownSkin");
        style.mx_internal::setLocalStyle('selectedOverSkin', ClassReference(null));
        keys.push("selectedOverSkin");
        style.mx_internal::setLocalStyle('selectedUpSkin', ClassReference(null));
        keys.push("selectedUpSkin");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.LinkButtonSkin"));
        keys.push("skin");
        style.mx_internal::setLocalStyle('upSkin', ClassReference(null));
        keys.push("upSkin");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "linkButtonStyle");
        conditions.push(condition);
        selector = new CSSSelector("LinkButton", conditions, selector);
        // LinkButton.linkButtonStyle
        selectorString = "LinkButton.linkButtonStyle";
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

        style.mx_internal::setLocalStyle('paddingBottom', 2);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 2);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 2);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 2);
        keys.push("paddingTop");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("LinkBar", conditions, selector);
        // LinkBar
        selectorString = "LinkBar";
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

        style.mx_internal::setLocalStyle('horizontalGap', 8);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('linkButtonStyleName', "linkButtonStyle");
        keys.push("linkButtonStyleName");
        style.mx_internal::setLocalStyle('paddingBottom', 2);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 2);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 2);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 2);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('separatorColor', 0xC4CCCC);
        keys.push("separatorColor");
        style.mx_internal::setLocalStyle('separatorSkin', ClassReference("mx.skins.halo.LinkSeparator"));
        keys.push("separatorSkin");
        style.mx_internal::setLocalStyle('separatorWidth', 1);
        keys.push("separatorWidth");
        style.mx_internal::setLocalStyle('verticalGap', 8);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ListBase", conditions, selector);
        // ListBase
        selectorString = "ListBase";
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

        style.mx_internal::setLocalStyle('borderStyle', "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('_creationPolicy', "auto");
        keys.push("_creationPolicy");
        style.mx_internal::setLocalStyle('dropIndicatorSkin', ClassReference("mx.skins.halo.ListDropIndicator"));
        keys.push("dropIndicatorSkin");
        style.mx_internal::setLocalStyle('paddingBottom', 2);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 2);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 2);
        keys.push("paddingTop");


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

        style.mx_internal::setLocalStyle('borderStyle', "menuBorder");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('branchDisabledIcon', ClassReference("mx.skins.spark.MenuArrowDisabled"));
        keys.push("branchDisabledIcon");
        style.mx_internal::setLocalStyle('branchIcon', ClassReference("mx.skins.spark.MenuArrow"));
        keys.push("branchIcon");
        style.mx_internal::setLocalStyle('checkDisabledIcon', ClassReference("mx.skins.spark.MenuCheckDisabled"));
        keys.push("checkDisabledIcon");
        style.mx_internal::setLocalStyle('checkIcon', ClassReference("mx.skins.spark.MenuCheck"));
        keys.push("checkIcon");
        style.mx_internal::setLocalStyle('dropIndicatorSkin', ClassReference("mx.skins.halo.ListDropIndicator"));
        keys.push("dropIndicatorSkin");
        style.mx_internal::setLocalStyle('horizontalGap', 6);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('leftIconGap', 18);
        keys.push("leftIconGap");
        style.mx_internal::setLocalStyle('rightIconGap', 15);
        keys.push("rightIconGap");
        style.mx_internal::setLocalStyle('paddingBottom', 1);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 1);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 1);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('radioDisabledIcon', ClassReference("mx.skins.spark.MenuRadioDisabled"));
        keys.push("radioDisabledIcon");
        style.mx_internal::setLocalStyle('radioIcon', ClassReference("mx.skins.spark.MenuRadio"));
        keys.push("radioIcon");
        style.mx_internal::setLocalStyle('separatorSkin', ClassReference("mx.skins.spark.MenuSeparatorSkin"));
        keys.push("separatorSkin");
        style.mx_internal::setLocalStyle('verticalAlign', "middle");
        keys.push("verticalAlign");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "popUpMenu");
        conditions.push(condition);
        selector = new CSSSelector("Menu", conditions, selector);
        // Menu.popUpMenu
        selectorString = "Menu.popUpMenu";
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

        style.mx_internal::setLocalStyle('fontWeight', "normal");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('textAlign', "start");
        keys.push("textAlign");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("MenuBar", conditions, selector);
        // MenuBar
        selectorString = "MenuBar";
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

        style.mx_internal::setLocalStyle('backgroundSkin', ClassReference("mx.skins.spark.ButtonSkin"));
        keys.push("backgroundSkin");
        style.mx_internal::setLocalStyle('itemSkin', ClassReference("mx.skins.spark.MenuItemSkin"));
        keys.push("itemSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("NavBar", conditions, selector);
        // NavBar
        selectorString = "NavBar";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.BorderSkin"));
        keys.push("borderSkin");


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

        style.mx_internal::setLocalStyle('downArrowSkin', ClassReference("mx.skins.spark.StepperDecrButtonSkin"));
        keys.push("downArrowSkin");
        style.mx_internal::setLocalStyle('focusRoundedCorners', "tr br");
        keys.push("focusRoundedCorners");
        style.mx_internal::setLocalStyle('upArrowSkin', ClassReference("mx.skins.spark.StepperIncrButtonSkin"));
        keys.push("upArrowSkin");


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
        style.mx_internal::setLocalStyle('borderAlpha', 0.5);
        keys.push("borderAlpha");
        style.mx_internal::setLocalStyle('borderColor', 0);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.PanelBorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('borderStyle', "default");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('cornerRadius', 0);
        keys.push("cornerRadius");
        style.mx_internal::setLocalStyle('paddingBottom', 0);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 0);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 0);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('resizeEndEffect', "Dissolve");
        keys.push("resizeEndEffect");
        style.mx_internal::setLocalStyle('resizeStartEffect', "Dissolve");
        keys.push("resizeStartEffect");
        style.mx_internal::setLocalStyle('statusStyleName', "windowStatus");
        keys.push("statusStyleName");
        style.mx_internal::setLocalStyle('titleBackgroundSkin', ClassReference("mx.core.UIComponent"));
        keys.push("titleBackgroundSkin");
        style.mx_internal::setLocalStyle('titleStyleName', "windowStyles");
        keys.push("titleStyleName");

        addedEffects = new Array();
        effects = style.mx_internal::effects;
        if (!effects)
        {
            effects = style.mx_internal::effects = [];
        }

          effects.push("resizeEndEffect");
          addedEffects.push("resizeEndEffect");
          effects.push("resizeStartEffect");
          addedEffects.push("resizeStartEffect");
        this.effectMap[selectorString] = addedEffects;

        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("PopUpButton", conditions, selector);
        // PopUpButton
        selectorString = "PopUpButton";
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

        style.mx_internal::setLocalStyle('arrowButtonWidth', 18);
        keys.push("arrowButtonWidth");
        style.mx_internal::setLocalStyle('paddingLeft', 3);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 3);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('popUpIcon', ClassReference("mx.skins.halo.PopUpIcon"));
        keys.push("popUpIcon");
        style.mx_internal::setLocalStyle('popUpGap', 0);
        keys.push("popUpGap");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.PopUpButtonSkin"));
        keys.push("skin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("PopUpMenuButton", conditions, selector);
        // PopUpMenuButton
        selectorString = "PopUpMenuButton";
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

        style.mx_internal::setLocalStyle('popUpStyleName', "popUpMenu");
        keys.push("popUpStyleName");
        style.mx_internal::setLocalStyle('popUpIcon', ClassReference("mx.skins.halo.PopUpMenuIcon"));
        keys.push("popUpIcon");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("PrintDataGrid", conditions, selector);
        // PrintDataGrid
        selectorString = "PrintDataGrid";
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

        style.mx_internal::setLocalStyle('alternatingItemColors', [0xFFFFFF, 0xFFFFFF]);
        keys.push("alternatingItemColors");
        style.mx_internal::setLocalStyle('borderColor', 0);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('headerSeparatorSkin', ClassReference("mx.skins.halo.DataGridHeaderSeparator"));
        keys.push("headerSeparatorSkin");
        style.mx_internal::setLocalStyle('headerStyleName', "dataGridStyles");
        keys.push("headerStyleName");
        style.mx_internal::setLocalStyle('horizontalGridLineColor', 0);
        keys.push("horizontalGridLineColor");
        style.mx_internal::setLocalStyle('horizontalGridLines', true);
        keys.push("horizontalGridLines");
        style.mx_internal::setLocalStyle('sortArrowSkin', ClassReference("mx.skins.spark.DataGridSortArrow"));
        keys.push("sortArrowSkin");
        style.mx_internal::setLocalStyle('stretchCursor', Embed(source = "Assets.swf", symbol = "cursorStretch"));
        keys.push("stretchCursor");
        style.mx_internal::setLocalStyle('verticalGridLineColor', 0x000000);
        keys.push("verticalGridLineColor");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ProgressBar", conditions, selector);
        // ProgressBar
        selectorString = "ProgressBar";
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

        style.mx_internal::setLocalStyle('barSkin', ClassReference("mx.skins.spark.ProgressBarSkin"));
        keys.push("barSkin");
        style.mx_internal::setLocalStyle('fontWeight', "bold");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('indeterminateMoveInterval', 14);
        keys.push("indeterminateMoveInterval");
        style.mx_internal::setLocalStyle('indeterminateSkin', ClassReference("mx.skins.spark.ProgressIndeterminateSkin"));
        keys.push("indeterminateSkin");
        style.mx_internal::setLocalStyle('leading', 0);
        keys.push("leading");
        style.mx_internal::setLocalStyle('maskSkin', ClassReference("mx.skins.spark.ProgressMaskSkin"));
        keys.push("maskSkin");
        style.mx_internal::setLocalStyle('trackSkin', ClassReference("mx.skins.spark.ProgressBarTrackSkin"));
        keys.push("trackSkin");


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

        style.mx_internal::setLocalStyle('disabledIcon', ClassReference(null));
        keys.push("disabledIcon");
        style.mx_internal::setLocalStyle('disabledSkin', ClassReference(null));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downIcon', ClassReference(null));
        keys.push("downIcon");
        style.mx_internal::setLocalStyle('downSkin', ClassReference(null));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('fontWeight', "normal");
        keys.push("fontWeight");
        style.mx_internal::setLocalStyle('horizontalGap', 3);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('icon', ClassReference("mx.skins.spark.RadioButtonSkin"));
        keys.push("icon");
        style.mx_internal::setLocalStyle('labelVerticalOffset', 1);
        keys.push("labelVerticalOffset");
        style.mx_internal::setLocalStyle('overIcon', ClassReference(null));
        keys.push("overIcon");
        style.mx_internal::setLocalStyle('overSkin', ClassReference(null));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('paddingBottom', -1);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 0);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', -1);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('selectedDisabledIcon', ClassReference(null));
        keys.push("selectedDisabledIcon");
        style.mx_internal::setLocalStyle('selectedDisabledSkin', ClassReference(null));
        keys.push("selectedDisabledSkin");
        style.mx_internal::setLocalStyle('selectedDownIcon', ClassReference(null));
        keys.push("selectedDownIcon");
        style.mx_internal::setLocalStyle('selectedDownSkin', ClassReference(null));
        keys.push("selectedDownSkin");
        style.mx_internal::setLocalStyle('selectedOverIcon', ClassReference(null));
        keys.push("selectedOverIcon");
        style.mx_internal::setLocalStyle('selectedOverSkin', ClassReference(null));
        keys.push("selectedOverSkin");
        style.mx_internal::setLocalStyle('selectedUpIcon', ClassReference(null));
        keys.push("selectedUpIcon");
        style.mx_internal::setLocalStyle('selectedUpSkin', ClassReference(null));
        keys.push("selectedUpSkin");
        style.mx_internal::setLocalStyle('skin', ClassReference(null));
        keys.push("skin");
        style.mx_internal::setLocalStyle('textAlign', "start");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('upIcon', ClassReference(null));
        keys.push("upIcon");
        style.mx_internal::setLocalStyle('upSkin', ClassReference(null));
        keys.push("upSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("RichTextEditor", conditions, selector);
        // RichTextEditor
        selectorString = "RichTextEditor";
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

        style.mx_internal::setLocalStyle('textAreaStyleName', "richTextEditorTextAreaStyle");
        keys.push("textAreaStyleName");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "richTextEditorTextAreaStyle");
        conditions.push(condition);
        selector = new CSSSelector("TextArea", conditions, selector);
        // TextArea.richTextEditorTextAreaStyle
        selectorString = "TextArea.richTextEditorTextAreaStyle";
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

        style.mx_internal::setLocalStyle('borderStyle', "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('horizontalScrollBarStyleName', "textAreaHScrollBarStyle");
        keys.push("horizontalScrollBarStyleName");
        style.mx_internal::setLocalStyle('verticalScrollBarStyleName', "textAreaVScrollBarStyle");
        keys.push("verticalScrollBarStyleName");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ScrollBar", conditions, selector);
        // ScrollBar
        selectorString = "ScrollBar";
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

        style.mx_internal::setLocalStyle('downArrowSkin', ClassReference("mx.skins.spark.ScrollBarDownButtonSkin"));
        keys.push("downArrowSkin");
        style.mx_internal::setLocalStyle('paddingBottom', 0);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 0);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 0);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('thumbOffset', 0);
        keys.push("thumbOffset");
        style.mx_internal::setLocalStyle('thumbSkin', ClassReference("mx.skins.spark.ScrollBarThumbSkin"));
        keys.push("thumbSkin");
        style.mx_internal::setLocalStyle('trackSkin', ClassReference("mx.skins.spark.ScrollBarTrackSkin"));
        keys.push("trackSkin");
        style.mx_internal::setLocalStyle('upArrowSkin', ClassReference("mx.skins.spark.ScrollBarUpButtonSkin"));
        keys.push("upArrowSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("ScrollControlBase", conditions, selector);
        // ScrollControlBase
        selectorString = "ScrollControlBase";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.BorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('focusRoundedCorners', " ");
        keys.push("focusRoundedCorners");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Slider", conditions, selector);
        // Slider
        selectorString = "Slider";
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

        style.mx_internal::setLocalStyle('dataTipOffset', 16);
        keys.push("dataTipOffset");
        style.mx_internal::setLocalStyle('dataTipPrecision', 2);
        keys.push("dataTipPrecision");
        style.mx_internal::setLocalStyle('labelOffset', -10);
        keys.push("labelOffset");
        style.mx_internal::setLocalStyle('showTrackHighlight', false);
        keys.push("showTrackHighlight");
        style.mx_internal::setLocalStyle('slideDuration', 300);
        keys.push("slideDuration");
        style.mx_internal::setLocalStyle('thumbOffset', 0);
        keys.push("thumbOffset");
        style.mx_internal::setLocalStyle('thumbSkin', ClassReference("mx.skins.spark.SliderThumbSkin"));
        keys.push("thumbSkin");
        style.mx_internal::setLocalStyle('tickColor', 0x6F7777);
        keys.push("tickColor");
        style.mx_internal::setLocalStyle('tickOffset', -6);
        keys.push("tickOffset");
        style.mx_internal::setLocalStyle('tickThickness', 1);
        keys.push("tickThickness");
        style.mx_internal::setLocalStyle('trackHighlightSkin', ClassReference("mx.skins.spark.SliderTrackHighlightSkin"));
        keys.push("trackHighlightSkin");
        style.mx_internal::setLocalStyle('trackSkin', ClassReference("mx.skins.spark.SliderTrackSkin"));
        keys.push("trackSkin");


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

        style.mx_internal::setLocalStyle('backgroundColor', 0xE5E6E7);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('borderColor', 0xA5A9AE);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('columnCount', 20);
        keys.push("columnCount");
        style.mx_internal::setLocalStyle('fontSize', 11);
        keys.push("fontSize");
        style.mx_internal::setLocalStyle('highlightColor', 0xFFFFFF);
        keys.push("highlightColor");
        style.mx_internal::setLocalStyle('horizontalGap', 0);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('paddingBottom', 5);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 5);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 5);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 4);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('previewHeight', 22);
        keys.push("previewHeight");
        style.mx_internal::setLocalStyle('previewWidth', 45);
        keys.push("previewWidth");
        style.mx_internal::setLocalStyle('shadowColor', 0x4D555E);
        keys.push("shadowColor");
        style.mx_internal::setLocalStyle('swatchBorderColor', 0x000000);
        keys.push("swatchBorderColor");
        style.mx_internal::setLocalStyle('swatchBorderSize', 1);
        keys.push("swatchBorderSize");
        style.mx_internal::setLocalStyle('swatchGridBackgroundColor', 0x000000);
        keys.push("swatchGridBackgroundColor");
        style.mx_internal::setLocalStyle('swatchGridBorderSize', 0);
        keys.push("swatchGridBorderSize");
        style.mx_internal::setLocalStyle('swatchHeight', 12);
        keys.push("swatchHeight");
        style.mx_internal::setLocalStyle('swatchHighlightColor', 0xFFFFFF);
        keys.push("swatchHighlightColor");
        style.mx_internal::setLocalStyle('swatchHighlightSize', 1);
        keys.push("swatchHighlightSize");
        style.mx_internal::setLocalStyle('swatchWidth', 12);
        keys.push("swatchWidth");
        style.mx_internal::setLocalStyle('textFieldStyleName', "swatchPanelTextField");
        keys.push("textFieldStyleName");
        style.mx_internal::setLocalStyle('textFieldWidth', 72);
        keys.push("textFieldWidth");
        style.mx_internal::setLocalStyle('verticalGap', 0);
        keys.push("verticalGap");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("SWFLoader", conditions, selector);
        // SWFLoader
        selectorString = "SWFLoader";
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

        style.mx_internal::setLocalStyle('brokenImageBorderSkin', ClassReference("mx.skins.halo.BrokenImageBorderSkin"));
        keys.push("brokenImageBorderSkin");
        style.mx_internal::setLocalStyle('brokenImageSkin', Embed(source = "Assets.swf", symbol = "__brokenImage"));
        keys.push("brokenImageSkin");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Tab", conditions, selector);
        // Tab
        selectorString = "Tab";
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

        style.mx_internal::setLocalStyle('disabledSkin', ClassReference(null));
        keys.push("disabledSkin");
        style.mx_internal::setLocalStyle('downSkin', ClassReference(null));
        keys.push("downSkin");
        style.mx_internal::setLocalStyle('overSkin', ClassReference(null));
        keys.push("overSkin");
        style.mx_internal::setLocalStyle('paddingBottom', 1);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingTop', 1);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('selectedDisabledSkin', ClassReference(null));
        keys.push("selectedDisabledSkin");
        style.mx_internal::setLocalStyle('selectedDownSkin', ClassReference(null));
        keys.push("selectedDownSkin");
        style.mx_internal::setLocalStyle('selectedOverSkin', ClassReference(null));
        keys.push("selectedOverSkin");
        style.mx_internal::setLocalStyle('selectedUpSkin', ClassReference(null));
        keys.push("selectedUpSkin");
        style.mx_internal::setLocalStyle('skin', ClassReference("mx.skins.spark.TabSkin"));
        keys.push("skin");
        style.mx_internal::setLocalStyle('upSkin', ClassReference(null));
        keys.push("upSkin");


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

        style.mx_internal::setLocalStyle('horizontalAlign', "left");
        keys.push("horizontalAlign");
        style.mx_internal::setLocalStyle('horizontalGap', -1);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('verticalAlign', "top");
        keys.push("verticalAlign");
        style.mx_internal::setLocalStyle('verticalGap', -1);
        keys.push("verticalGap");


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

        style.mx_internal::setLocalStyle('backgroundColor', 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('borderColor', 0x696969);
        keys.push("borderColor");
        style.mx_internal::setLocalStyle('borderStyle', "solid");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('horizontalAlign', "left");
        keys.push("horizontalAlign");
        style.mx_internal::setLocalStyle('horizontalGap', -1);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('paddingTop', 10);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('tabOffset', 0);
        keys.push("tabOffset");


        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "textAreaVScrollBarStyle");
        conditions.push(condition);
        selector = new CSSSelector("HScrollBar", conditions, selector);
        // HScrollBar.textAreaVScrollBarStyle
        selectorString = "HScrollBar.textAreaVScrollBarStyle";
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



        selector = null;
        conditions = null;
        conditions = [];
        condition = new CSSCondition("class", "textAreaHScrollBarStyle");
        conditions.push(condition);
        selector = new CSSSelector("VScrollBar", conditions, selector);
        // VScrollBar.textAreaHScrollBarStyle
        selectorString = "VScrollBar.textAreaHScrollBarStyle";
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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.TextInputBorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('paddingTop', 2);
        keys.push("paddingTop");
        style.mx_internal::setLocalStyle('paddingLeft', 2);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 2);
        keys.push("paddingRight");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("TileList", conditions, selector);
        // TileList
        selectorString = "TileList";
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

        style.mx_internal::setLocalStyle('paddingLeft', 2);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 2);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('textAlign', "center");
        keys.push("textAlign");
        style.mx_internal::setLocalStyle('verticalAlign', "middle");
        keys.push("verticalAlign");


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

        style.mx_internal::setLocalStyle('backgroundColor', 0xFFFFFF);
        keys.push("backgroundColor");
        style.mx_internal::setLocalStyle('closeButtonDisabledSkin', Embed(source = "Assets.swf", symbol = "CloseButtonDisabled"));
        keys.push("closeButtonDisabledSkin");
        style.mx_internal::setLocalStyle('closeButtonDownSkin', Embed(source = "Assets.swf", symbol = "CloseButtonDown"));
        keys.push("closeButtonDownSkin");
        style.mx_internal::setLocalStyle('closeButtonOverSkin', Embed(source = "Assets.swf", symbol = "CloseButtonOver"));
        keys.push("closeButtonOverSkin");
        style.mx_internal::setLocalStyle('closeButtonUpSkin', Embed(source = "Assets.swf", symbol = "CloseButtonUp"));
        keys.push("closeButtonUpSkin");
        style.mx_internal::setLocalStyle('paddingBottom', 4);
        keys.push("paddingBottom");
        style.mx_internal::setLocalStyle('paddingLeft', 4);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 4);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('paddingTop', 4);
        keys.push("paddingTop");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("Tree", conditions, selector);
        // Tree
        selectorString = "Tree";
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

        style.mx_internal::setLocalStyle('defaultLeafIcon', Embed(source = "Assets.swf", symbol = "TreeNodeIcon"));
        keys.push("defaultLeafIcon");
        style.mx_internal::setLocalStyle('disclosureClosedIcon', Embed(source = "Assets.swf", symbol = "TreeDisclosureClosed"));
        keys.push("disclosureClosedIcon");
        style.mx_internal::setLocalStyle('disclosureOpenIcon', Embed(source = "Assets.swf", symbol = "TreeDisclosureOpen"));
        keys.push("disclosureOpenIcon");
        style.mx_internal::setLocalStyle('folderClosedIcon', Embed(source = "Assets.swf", symbol = "TreeFolderClosed"));
        keys.push("folderClosedIcon");
        style.mx_internal::setLocalStyle('folderOpenIcon', Embed(source = "Assets.swf", symbol = "TreeFolderOpen"));
        keys.push("folderOpenIcon");
        style.mx_internal::setLocalStyle('paddingLeft', 2);
        keys.push("paddingLeft");
        style.mx_internal::setLocalStyle('paddingRight', 0);
        keys.push("paddingRight");
        style.mx_internal::setLocalStyle('verticalAlign', "middle");
        keys.push("verticalAlign");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VDividedBox", conditions, selector);
        // VDividedBox
        selectorString = "VDividedBox";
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

        style.mx_internal::setLocalStyle('dividerAffordance', 6);
        keys.push("dividerAffordance");
        style.mx_internal::setLocalStyle('dividerAlpha', 0.75);
        keys.push("dividerAlpha");
        style.mx_internal::setLocalStyle('dividerColor', 0x6F7777);
        keys.push("dividerColor");
        style.mx_internal::setLocalStyle('dividerSkin', Embed(source = "Assets.swf", symbol = "mx.skins.BoxDividerSkin"));
        keys.push("dividerSkin");
        style.mx_internal::setLocalStyle('dividerThickness', 3);
        keys.push("dividerThickness");
        style.mx_internal::setLocalStyle('horizontalDividerCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.HBoxDivider"));
        keys.push("horizontalDividerCursor");
        style.mx_internal::setLocalStyle('horizontalGap', 10);
        keys.push("horizontalGap");
        style.mx_internal::setLocalStyle('verticalDividerCursor', Embed(source = "Assets.swf", symbol = "mx.skins.cursor.VBoxDivider"));
        keys.push("verticalDividerCursor");
        style.mx_internal::setLocalStyle('verticalGap', 10);
        keys.push("verticalGap");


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

        style.mx_internal::setLocalStyle('borderSkin', ClassReference("mx.skins.spark.BorderSkin"));
        keys.push("borderSkin");
        style.mx_internal::setLocalStyle('borderStyle', "none");
        keys.push("borderStyle");
        style.mx_internal::setLocalStyle('layoutDirection', "ltr");
        keys.push("layoutDirection");


        selector = null;
        conditions = null;
        conditions = null;
        selector = new CSSSelector("VRule", conditions, selector);
        // VRule
        selectorString = "VRule";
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

        style.mx_internal::setLocalStyle('strokeColor', 0xC4CCCC);
        keys.push("strokeColor");
        style.mx_internal::setLocalStyle('strokeWidth', 2);
        keys.push("strokeWidth");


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

        style.mx_internal::setLocalStyle('dataTipPlacement', "left");
        keys.push("dataTipPlacement");
        style.mx_internal::setLocalStyle('tickLength', 3);
        keys.push("tickLength");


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
