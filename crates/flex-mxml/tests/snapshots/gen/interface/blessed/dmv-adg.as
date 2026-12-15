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
import mx.controls.List;
import mx.controls.AdvancedDataGrid;
import mx.controls.columns;
import mx.controls.advancedDataGridClasses.AdvancedDataGridColumn;
import mx.controls.advancedDataGridClasses.AdvancedDataGridColumn;
import mx.controls.AdvancedDataGrid;
import mx.controls.columns;
import mx.controls.advancedDataGridClasses.AdvancedDataGridColumn;
import mx.controls.advancedDataGridClasses.AdvancedDataGridColumn;
import mx.controls.Button;
import mx.controls.AdvancedDataGrid;
import mx.controls.columns;
import mx.controls.advancedDataGridClasses.AdvancedDataGridColumn;
import mx.controls.advancedDataGridClasses.AdvancedDataGridColumn;

public class ADGTests extends mx.containers.VBox
{
	public function ADGTests() {}


	[Bindable]
	public var testList : mx.controls.List;
	[Bindable]
	public var testADG : mx.controls.AdvancedDataGrid;
	[Bindable]
	public var testADG2 : mx.controls.AdvancedDataGrid;
	[Bindable]
	public var addNodeButton : mx.controls.Button;
	[Bindable]
	public var testADG3 : mx.controls.AdvancedDataGrid;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "ADGTests.mxml:0,0";

}}
