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
import mx.containers.HBox;
import mx.charts.ColumnChart;
import mx.controls.horizontalAxis;
import mx.charts.CategoryAxis;
import mx.controls.series;
import mx.charts.series.ColumnSeries;
import mx.charts.series.ColumnSeries;
import mx.charts.BarChart;
import mx.controls.verticalAxis;
import mx.charts.CategoryAxis;
import mx.controls.series;
import mx.charts.series.BarSeries;
import mx.charts.series.BarSeries;
import mx.charts.PieChart;
import mx.controls.series;
import mx.charts.series.PieSeries;

public class ChartsTests extends mx.containers.VBox
{
	public function ChartsTests() {}


	[Bindable]
	public var testColumnChart : mx.charts.ColumnChart;
	[Bindable]
	public var series1 : mx.charts.series.ColumnSeries;
	[Bindable]
	public var series2 : mx.charts.series.ColumnSeries;
	[Bindable]
	public var testBarChart : mx.charts.BarChart;
	[Bindable]
	public var bSeries1 : mx.charts.series.BarSeries;
	[Bindable]
	public var bSeries2 : mx.charts.series.BarSeries;
	[Bindable]
	public var testPieChart : mx.charts.PieChart;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "ChartsTests.mxml:0,0";

}}
