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
import mx.containers.VBox;
import mx.containers.VBox;
import mx.controls.Button;
import mx.controls.Label;
import mx.controls.CheckBox;
import mx.controls.RadioButtonGroup;
import mx.controls.RadioButton;
import mx.controls.RadioButton;
import mx.controls.RadioButton;

public class FocusManagerTests extends mx.containers.VBox
{
	public function FocusManagerTests() {}


	[Bindable]
	public var testButton : mx.controls.Button;
	[Bindable]
	public var testLabel : mx.controls.Label;
	[Bindable]
	public var testCheckBox : mx.controls.CheckBox;
	[Bindable]
	public var halo1 : mx.controls.RadioButtonGroup;
	[Bindable]
	public var testRadio1 : mx.controls.RadioButton;
	[Bindable]
	public var testRadio2 : mx.controls.RadioButton;
	[Bindable]
	public var testRadio3 : mx.controls.RadioButton;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "FocusManagerTests.mxml:0,0";

}}
