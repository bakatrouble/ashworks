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
import spark.formatters.DateTimeFormatter;
import spark.formatters.DateTimeFormatter;
import spark.formatters.DateTimeFormatter;
import spark.formatters.DateTimeFormatter;
import spark.formatters.DateTimeFormatter;
import mx.containers.Form;
import spark.components.Label;
import spark.components.Label;
import mx.containers.FormItem;
import spark.components.TextInput;
import mx.containers.FormItem;
import spark.components.TextInput;

public class DateTimeFormatterTests extends spark.components.Group
{
	public function DateTimeFormatterTests() {}


	[Bindable]
	public var dtFormatterNoLocaleInline : spark.formatters.DateTimeFormatter;
	[Bindable]
	public var dtFormatter : spark.formatters.DateTimeFormatter;
	[Bindable]
	public var dtFormatterShortDate : spark.formatters.DateTimeFormatter;
	[Bindable]
	public var dtFormatterShortTime : spark.formatters.DateTimeFormatter;
	[Bindable]
	public var dtFormatterPattern : spark.formatters.DateTimeFormatter;
	[Bindable]
	public var getLocale : spark.components.Label;
	[Bindable]
	public var dateShort : spark.components.TextInput;
	[Bindable]
	public var timeShort : spark.components.TextInput;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "DateTimeFormatterTests.mxml:0,0";

}}
