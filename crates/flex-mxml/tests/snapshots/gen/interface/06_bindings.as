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
import spark.components.Application;
import spark.components.Application;
import spark.components.TextInput;
import spark.components.Label;
import spark.components.Label;
import spark.components.Label;
import spark.components.Label;
import spark.components.Label;
import spark.components.Application;

public class Bindings extends spark.components.Application
{
	public function Bindings() {}


	[Bindable]
	public var nameInput : spark.components.TextInput;
	[Bindable]
	public var msg : spark.components.Label;
	[Bindable]
	public var city : spark.components.Label;
	[Bindable]
	public var totalLabel : spark.components.Label;
	[Bindable]
	public var xmllabel : spark.components.Label;
	[Bindable]
	public var echo : spark.components.Label;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "Bindings.mxml:0,0";

}}
