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
import spark.components.supportClasses.ItemRenderer;
import spark.components.supportClasses.ItemRenderer;
import spark.components.states;
import spark.primitives.Rect;
import spark.components.stroke.normalAndShowsCaret;
import mx.graphics.SolidColorStroke;
import spark.components.stroke.hoveredAndShowsCaret;
import mx.graphics.SolidColorStroke;
import spark.components.stroke.selectedAndShowsCaret;
import mx.graphics.SolidColorStroke;
import spark.components.fill;
import mx.graphics.SolidColor;
import spark.components.Group;

public class DefaultComplexItemRenderer extends spark.components.supportClasses.ItemRenderer
{
	public function DefaultComplexItemRenderer() {}


	[Bindable]
	public var contentGroup: spark.components.Group;

	mx_internal var _bindings: Array;
	mx_internal var _watchers: Array;
	mx_internal var _bindingsByDestination: Object;
	mx_internal var _bindingsBeginWithWord: Object;

include "DefaultComplexItemRenderer.mxml:0,0";

}}
