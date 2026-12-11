package skins
{
import mx.core.UIComponent;
import mx.core.EdgeMetrics;
import mx.core.IBorder;
import mx.core.IFlexAsset;
import mx.core.IFlexDisplayObject;
import mx.utils.NameUtil;

[ExcludeClass]
public class FullSkin extends mx.core.UIComponent
    implements IBorder, IFlexAsset, IFlexDisplayObject
{
    public function FullSkin()
    {
        super();

        try
        {
            name = NameUtil.createUniqueName(this);
        }
        catch(e:Error)
        {
        }

        _measuredWidth = width;
        _measuredHeight = height;

    }

    public function get borderMetrics():EdgeMetrics
    {
        if (scale9Grid == null)
        {
            return EdgeMetrics.EMPTY;
        }
        else
        {
            return new EdgeMetrics(scale9Grid.left,
                                   scale9Grid.top,
                                   Math.ceil(measuredWidth - scale9Grid.right),
                                   Math.ceil(measuredHeight - scale9Grid.bottom));
        }
    }

    private var _measuredHeight:Number;

    public function get measuredHeight():Number
    {
        return _measuredHeight;
    }

    private var _measuredWidth:Number;

    public function get measuredWidth():Number
    {
        return _measuredWidth;
    }

    public function move(x:Number, y:Number):void
    {
        this.x = x;
        this.y = y;
    }

    public function setActualSize(newWidth:Number, newHeight:Number):void
    {
        if (width != newWidth)
        {
            width = newWidth;
        }

        if (height != newHeight)
        {
            height = newHeight;
        }
    }

    override public function toString():String
    {
        return NameUtil.displayObjectToString(this);
    }

}
}
