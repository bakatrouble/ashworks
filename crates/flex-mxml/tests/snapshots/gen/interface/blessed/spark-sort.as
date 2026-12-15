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
import spark.collections.SortField;
import spark.collections.Sort;
import mx.collections.SortField;
import spark.collections.Sort;

public class SortTests extends spark.components.Group
{
	public function SortTests() {}


	[Bindable]
	public var mySparkSortField : spark.collections.SortField;
	[Bindable]
	public var mySparkSort : spark.collections.Sort;
	[Bindable]
	public var myMXSortField : mx.collections.SortField;
	[Bindable]
	public var myMXSort : spark.collections.Sort;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "SortTests.mxml:0,0";

}}
