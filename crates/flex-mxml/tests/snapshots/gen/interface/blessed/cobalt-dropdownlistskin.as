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
import spark.components.PopUpAnchor;
import spark.components.Group;
import spark.primitives.RectangularDropShadow;
import spark.primitives.Rect;
import spark.components.stroke;
import mx.graphics.SolidColorStroke;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Scroller;
import spark.components.DataGroup;
import spark.components.layout;
import spark.layouts.VerticalLayout;
import spark.components.Button;
import spark.components.Label;

public class DropDownListSkin extends spark.components.supportClasses.Skin
{
	public function DropDownListSkin() {}


	[Bindable]
	public var popUp : spark.components.PopUpAnchor;
	[Bindable]
	public var dropDown : spark.components.Group;
	[Bindable]
	public var dropShadow : spark.primitives.RectangularDropShadow;
	[Bindable]
	public var border : spark.primitives.Rect;
	[Bindable]
	public var borderStroke : mx.graphics.SolidColorStroke;
	[Bindable]
	public var background : spark.primitives.Rect;
	[Bindable]
	public var bgFill : mx.graphics.SolidColor;
	[Bindable]
	public var scroller : spark.components.Scroller;
	[Bindable]
	public var dataGroup : spark.components.DataGroup;
	[Bindable]
	public var openButton : spark.components.Button;
	[Bindable]
	public var labelDisplay : spark.components.Label;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "DropDownListSkin.mxml:0,0";

}}
