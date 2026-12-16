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
import spark.components.stroke;
import mx.graphics.SolidColorStroke;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.RichEditableText;

public class NumericStepperTextInputSkin extends spark.components.supportClasses.Skin
{
	public function NumericStepperTextInputSkin() {}


	[Bindable]
	public var border : spark.primitives.Rect;
	[Bindable]
	public var borderStroke : mx.graphics.SolidColorStroke;
	[Bindable]
	public var background : spark.primitives.Rect;
	[Bindable]
	public var bgFill : mx.graphics.SolidColor;
	[Bindable]
	public var shadow : spark.primitives.Rect;
	[Bindable]
	public var textDisplay : spark.components.RichEditableText;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "NumericStepperTextInputSkin.mxml:0,0";

}}
