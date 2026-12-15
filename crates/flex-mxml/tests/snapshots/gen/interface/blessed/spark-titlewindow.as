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
import spark.components.PopUpAnchor;
import spark.components.TitleWindow;
import spark.components.layout;
import spark.layouts.VerticalLayout;
import spark.components.Button;
import spark.components.Button;

public class TitleWindowTests extends spark.components.Group
{
	public function TitleWindowTests() {}


	[Bindable]
	public var pua : spark.components.PopUpAnchor;
	[Bindable]
	public var popUp : spark.components.TitleWindow;
	[Bindable]
	public var titleWindowButton : spark.components.Button;
	[Bindable]
	public var popUpButton : spark.components.Button;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "TitleWindowTests.mxml:0,0";

}}
