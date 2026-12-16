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
import spark.components.Group;
import spark.components.Group;
import spark.components.layout;
import spark.layouts.TileLayout;
import spark.primitives.Graphic;
import spark.components.mask;
import spark.components.Group;
import spark.primitives.Ellipse;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.primitives.Rect;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Group;
import spark.primitives.BitmapImage;

public class FXG2RuntimeTests extends spark.components.Group
{
	public function FXG2RuntimeTests() {}


	[Bindable]
	public var graphic1 : spark.primitives.Graphic;
	[Bindable]
	public var rect1 : spark.primitives.Rect;
	[Bindable]
	public var bitmapGroup : spark.components.Group;
	[Bindable]
	public var image1 : spark.primitives.BitmapImage;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "FXG2RuntimeTests.mxml:0,0";

}}
