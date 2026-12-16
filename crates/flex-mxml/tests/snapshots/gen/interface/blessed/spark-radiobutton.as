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
import spark.components.Panel;
import spark.components.Panel;
import spark.components.RadioButtonGroup;
import spark.components.layout;
import spark.layouts.VerticalLayout;
import spark.components.RadioButton;
import spark.components.RadioButton;
import spark.components.RadioButton;

public class RadioButtonTests extends spark.components.Panel
{
	public function RadioButtonTests() {}


	[Bindable]
	public var spark : spark.components.RadioButtonGroup;
	[Bindable]
	public var testRadio1 : spark.components.RadioButton;
	[Bindable]
	public var testRadio2 : spark.components.RadioButton;
	[Bindable]
	public var testRadio3 : spark.components.RadioButton;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "RadioButtonTests.mxml:0,0";

}}
