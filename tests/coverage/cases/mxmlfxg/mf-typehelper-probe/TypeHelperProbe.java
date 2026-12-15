package com.adobe.internal.fxg.swf;

import com.adobe.fxg.FXGVersion;
import com.adobe.internal.fxg.dom.GraphicNode;
import com.adobe.internal.fxg.dom.fills.BitmapFillNode;
import com.adobe.internal.fxg.dom.fills.LinearGradientFillNode;
import com.adobe.internal.fxg.dom.fills.RadialGradientFillNode;
import com.adobe.internal.fxg.dom.transforms.MatrixNode;
import com.adobe.internal.fxg.dom.types.FillMode;

import flash.swf.tags.DefineBits;
import flash.swf.types.Rect;

/** Direct exercise of the TypeHelper SWF-type conversion helpers. */
public class TypeHelperProbe {
    static MatrixNode matrix(double a, double b, double c, double d, double tx, double ty) {
        MatrixNode m = new MatrixNode();
        m.a = a; m.b = b; m.c = c; m.d = d; m.tx = tx; m.ty = ty;
        return m;
    }

    public static void main(String[] args) {
        Rect r = TypeHelper.rect(0, 0, 100, 50);
        TypeHelper.rect(100, 50);

        MatrixNode mn = matrix(1.2, 0.1, -0.1, 0.9, 5, 7);

        // linear: node-matrix branch
        LinearGradientFillNode l1 = new LinearGradientFillNode();
        l1.matrix = mn;
        TypeHelper.linearGradientMatrix(l1, r);
        // linear: no matrix, rotation not a multiple of 90 (angle normalization)
        LinearGradientFillNode l2 = new LinearGradientFillNode();
        l2.rotation = 37;
        TypeHelper.linearGradientMatrix(l2, r);
        // linear: negative angle, only x defined (ty forced to 0), scale clamp
        LinearGradientFillNode l3 = new LinearGradientFillNode();
        l3.rotation = -45; l3.x = 10; l3.scaleX = 1;
        TypeHelper.linearGradientMatrix(l3, r);
        // linear: only y defined (tx forced to 0)
        LinearGradientFillNode l4 = new LinearGradientFillNode();
        l4.rotation = 180; l4.y = 10;
        TypeHelper.linearGradientMatrix(l4, r);
        // linear: both x and y defined, scaleX clamp negative
        LinearGradientFillNode l5 = new LinearGradientFillNode();
        l5.x = 2; l5.y = 3; l5.scaleX = -1;
        TypeHelper.linearGradientMatrix(l5, r);

        // radial: node-matrix branch and default branch
        RadialGradientFillNode rg1 = new RadialGradientFillNode();
        rg1.matrix = mn;
        TypeHelper.radialGradientMatrix(rg1, r);
        RadialGradientFillNode rg2 = new RadialGradientFillNode();
        rg2.scaleX = 20; rg2.scaleY = 20; rg2.rotation = 15;
        TypeHelper.radialGradientMatrix(rg2, r);

        DefineBits img = new DefineBits(6);
        img.width = 20; img.height = 20;
        GraphicNode doc = new GraphicNode();
        doc.setAttribute("version", "2.0");
        // bitmap: node-matrix branch
        BitmapFillNode b1 = new BitmapFillNode();
        b1.matrix = mn;
        TypeHelper.bitmapFillMatrix(b1, img, r);
        // bitmap: v2 SCALE fillMode, negative rotation (normalization loop)
        BitmapFillNode b2 = new BitmapFillNode();
        b2.fillMode = FillMode.SCALE; b2.rotation = -30;
        b2.setDocumentNode(doc);
        TypeHelper.bitmapFillMatrix(b2, img, r);
        // bitmap: v1/clip branch
        GraphicNode doc1 = new GraphicNode();
        doc1.setAttribute("version", "1.0");
        BitmapFillNode b3 = new BitmapFillNode();
        b3.fillMode = FillMode.CLIP; b3.x = 1; b3.y = 2;
        b3.setDocumentNode(doc1);
        TypeHelper.bitmapFillMatrix(b3, img, r);

        TypeHelper.cxFormWithAlpha(0.5);
        TypeHelper.cxFormWithAlpha(1, 1, 1, 1, 5, 5, 5, 5);
        TypeHelper.gradientRatio(0.5);
        TypeHelper.colorARGB(0x112233, 0.5);
        TypeHelper.fixed(1.5);
        TypeHelper.fixed8(0.5);
        System.out.println("typehelpers ok");
    }
}
