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
import mx.controls.Tree;
import mx.controls.itemRenderer;
import mx.controls.DataGrid;
import mx.controls.columns;
import mx.controls.dataGridClasses.DataGridColumn;
import mx.controls.itemRenderer;
import mx.controls.itemEditor;
import mx.controls.dataGridClasses.DataGridColumn;

public class MXItemRendererTests extends mx.containers.VBox
{
	public function MXItemRendererTests() {}


	[Bindable]
	public var testTree : mx.controls.Tree;
	[Bindable]
	public var testDataGrid : mx.controls.DataGrid;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "MXItemRendererTests.mxml:0,0";

}}
