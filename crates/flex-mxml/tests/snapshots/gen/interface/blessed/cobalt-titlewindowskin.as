package 
{
import flash.accessibility.*;
import flash.debugger.*;
import flash.display.*;
import flash.errors.*;
import flash.events.*;
import flash.external.*;
import flash.geom.*;
import flash.media.*;
import flash.net.*;
import flash.printing.*;
import flash.profiler.*;
import flash.system.*;
import flash.text.*;
import flash.ui.*;
import flash.utils.*;
import flash.xml.*;
import mx.binding.*;
import mx.core.ClassFactory;
import mx.core.DeferredInstanceFromClass;
import mx.core.DeferredInstanceFromFunction;
import mx.core.IDeferredInstance;
import mx.core.IFactory;
import mx.core.IFlexModuleFactory;
import mx.core.IPropertyChangeNotifier;
import mx.core.mx_internal;
import mx.filters.*;
import mx.styles.*;
import spark.components.supportClasses.Skin;
import spark.components.supportClasses.Skin;
import spark.components.states;
import spark.primitives.Rect;
import spark.components.filters;
import spark.filters.DropShadowFilter;
import spark.components.Group;
import spark.components.Group;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Group;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.primitives.Rect;
import spark.components.stroke;
import mx.graphics.SolidColorStroke;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Group;
import spark.components.layout;
import spark.layouts.VerticalLayout;
import spark.components.Group;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.LinearGradient;
import mx.graphics.GradientEntry;
import mx.graphics.GradientEntry;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.LinearGradient;
import mx.graphics.GradientEntry;
import mx.graphics.GradientEntry;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.LinearGradient;
import mx.graphics.GradientEntry;
import mx.graphics.GradientEntry;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.LinearGradient;
import mx.graphics.GradientEntry;
import mx.graphics.GradientEntry;
import mx.graphics.GradientEntry;
import mx.graphics.GradientEntry;
import spark.components.filters;
import spark.filters.GlowFilter;
import spark.components.Group;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Label;
import spark.components.Group;
import spark.components.Button;
import spark.components.Group;
import spark.components.Group;
import spark.components.Group;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.stroke;
import mx.graphics.SolidColorStroke;
import spark.components.Group;
import spark.components.layout;
import spark.layouts.HorizontalLayout;

public class TitleWindowSkin extends spark.components.supportClasses.Skin
{
	public function TitleWindowSkin() {}


	[Bindable]
	public var topGroupMask : spark.components.Group;
	[Bindable]
	public var topMaskRect : spark.primitives.Rect;
	[Bindable]
	public var bottomGroupMask : spark.components.Group;
	[Bindable]
	public var bottomMaskRect : spark.primitives.Rect;
	[Bindable]
	public var border : spark.primitives.Rect;
	[Bindable]
	public var background : spark.primitives.Rect;
	[Bindable]
	public var topGroup : spark.components.Group;
	[Bindable]
	public var innerBorder : spark.primitives.Rect;
	[Bindable]
	public var insetBorder : spark.primitives.Rect;
	[Bindable]
	public var fill : spark.primitives.Rect;
	[Bindable]
	public var titleDisplay : spark.components.Label;
	[Bindable]
	public var moveArea : spark.components.Group;
	[Bindable]
	public var closeButton : spark.components.Button;
	[Bindable]
	public var contentGroup : spark.components.Group;
	[Bindable]
	public var bottomGroup : spark.components.Group;
	[Bindable]
	public var controlBarGroup : spark.components.Group;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

}}
