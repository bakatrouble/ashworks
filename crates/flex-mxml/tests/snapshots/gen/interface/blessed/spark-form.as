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
import spark.components.Form;
import spark.components.FormHeading;
import spark.components.FormItem;
import spark.components.TextInput;
import spark.components.TextInput;
import spark.components.TextInput;
import spark.components.helpContent;
import spark.components.Label;
import spark.components.Button;
import spark.components.FormItem;
import spark.components.Button;
import spark.components.FormItem;
import spark.components.ComboBox;
import spark.components.FormItem;
import spark.components.TextInput;
import spark.components.helpContent;
import spark.components.Label;
import spark.components.SkinnableContainer;

public class FormTests extends spark.components.SkinnableContainer
{
	public function FormTests() {}


	[Bindable]
	public var form1 : spark.components.Form;
	[Bindable]
	public var formItem1 : spark.components.FormItem;
	[Bindable]
	public var formItem2 : spark.components.FormItem;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "FormTests.mxml:0,0";

}}
