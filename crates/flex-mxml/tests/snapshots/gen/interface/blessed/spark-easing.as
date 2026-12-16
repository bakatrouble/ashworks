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
import spark.components.SkinnableContainer;
import spark.components.SkinnableContainer;
import spark.components.layout;
import spark.layouts.BasicLayout;
import mx.effects.Parallel;
import spark.effects.Move;
import spark.components.easer;
import spark.effects.easing.Bounce;
import spark.effects.Move;
import spark.components.easer;
import spark.effects.easing.Elastic;
import spark.primitives.Line;
import spark.components.stroke;
import mx.graphics.SolidColorStroke;
import spark.components.Group;
import spark.primitives.Ellipse;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Group;
import spark.primitives.Ellipse;
import spark.components.fill;
import mx.graphics.SolidColor;

public class EasingTests extends spark.components.SkinnableContainer
{
	public function EasingTests() {}


	[Bindable]
	public var bd : mx.effects.Parallel;
	[Bindable]
	public var m1 : spark.effects.Move;
	[Bindable]
	public var m2 : spark.effects.Move;
	[Bindable]
	public var bl : spark.components.Group;
	[Bindable]
	public var rl : spark.components.Group;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

}}
