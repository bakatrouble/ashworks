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
import spark.components.VGroup;
import mx.controls.DateChooser;
import spark.components.TextInput;
import spark.components.Button;
import spark.components.CheckBox;
import spark.primitives.BitmapImage;

public class LayoutDirectionTests extends spark.components.Group
{
	public function LayoutDirectionTests() {}


	[Bindable]
	public var testGroup : spark.components.VGroup;
	[Bindable]
	public var mx_datechooser : mx.controls.DateChooser;
	[Bindable]
	public var spark_textinput : spark.components.TextInput;
	[Bindable]
	public var spark_button : spark.components.Button;
	[Bindable]
	public var spark_checkbox : spark.components.CheckBox;
	[Bindable]
	public var spark_image : spark.primitives.BitmapImage;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

}}
