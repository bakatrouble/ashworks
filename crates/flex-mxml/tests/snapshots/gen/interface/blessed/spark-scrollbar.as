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
import spark.layouts.VerticalLayout;
import spark.components.CheckBox;
import spark.components.VScrollBar;
import spark.components.HScrollBar;

public class ScrollBarTests extends spark.components.Group
{
	public function ScrollBarTests() {}


	[Bindable]
	public var enabler : spark.components.CheckBox;
	[Bindable]
	public var testVScrollBar : spark.components.VScrollBar;
	[Bindable]
	public var testHScrollBar : spark.components.HScrollBar;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "ScrollBarTests.mxml:0,0";

}}
