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
import spark.components.DataGroup;
import spark.components.layout;
import spark.components.supportClasses.ButtonBarHorizontalLayout;

public class ButtonBarSkin extends spark.components.supportClasses.Skin
{
	public function ButtonBarSkin() {}


import Class;
	[Bindable]
	public var firstButton: Class;
import Class;
	[Bindable]
	public var middleButton: Class;
import Class;
	[Bindable]
	public var lastButton: Class;
	[Bindable]
	public var dataGroup: spark.components.DataGroup;

	mx_internal var _bindings: Array;
	mx_internal var _watchers: Array;
	mx_internal var _bindingsByDestination: Object;
	mx_internal var _bindingsBeginWithWord: Object;

}}
