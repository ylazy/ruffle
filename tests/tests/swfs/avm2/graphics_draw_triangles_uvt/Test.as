package {
    import flash.display.BitmapData;
    import flash.display.GraphicsTrianglePath;
    import flash.display.IGraphicsData;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.events.Event;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;

    [SWF(width="128", height="64", backgroundColor="#000000")]
    public class Test extends MovieClip {
        public function Test() {
            var bmp:BitmapData = new BitmapData(16, 16, false, 0xFF0000);
            bmp.fillRect(new Rectangle(8, 0, 8, 8), 0x00FF00);
            bmp.fillRect(new Rectangle(0, 8, 8, 8), 0x0000FF);
            bmp.fillRect(new Rectangle(8, 8, 8, 8), 0xFFFF00);

            // 1. Indexed UV mapping (ignores beginBitmapFill matrix) + swapped horizontal UVs
            var s1:Shape = new Shape();
            var m:Matrix = new Matrix();
            m.translate(8, 8);
            s1.graphics.beginBitmapFill(bmp, m, false, false);
            s1.graphics.drawTriangles(
                Vector.<Number>([0, 0, 32, 0, 32, 32, 0, 32]),
                Vector.<int>([0, 1, 2, 0, 2, 3]),
                Vector.<Number>([1, 0, 0, 0, 0, 1, 1, 1])
            );
            s1.graphics.endFill();
            addChild(s1);

            var out1:BitmapData = new BitmapData(32, 32, false, 0x000000);
            out1.draw(s1);
            trace("1_swapped_u: TL=" + hex(out1.getPixel(4, 4))
                + " TR=" + hex(out1.getPixel(28, 4))
                + " BL=" + hex(out1.getPixel(4, 28))
                + " BR=" + hex(out1.getPixel(28, 28)));

            // 2. Sequential UV mapping (cropped sub-region U=[0.5..1.0], V=[0.5..1.0] -> yellow)
            var s2:Shape = new Shape();
            s2.x = 32;
            s2.graphics.beginBitmapFill(bmp, null, false, false);
            s2.graphics.drawTriangles(
                Vector.<Number>([
                    0, 0, 32, 0, 32, 32,
                    0, 0, 32, 32, 0, 32
                ]),
                null,
                Vector.<Number>([
                    0.5, 0.5, 1.0, 0.5, 1.0, 1.0,
                    0.5, 0.5, 1.0, 1.0, 0.5, 1.0
                ])
            );
            s2.graphics.endFill();
            addChild(s2);

            var out2:BitmapData = new BitmapData(32, 32, false, 0x000000);
            out2.draw(s2);
            trace("2_seq_crop: center=" + hex(out2.getPixel(16, 16)));

            // 3. 3-component UVT perspective mapping (top t=1.0, bottom t=0.25)
            // At y=20, affine v=0.625 (bottom half -> blue), perspective v=0.294 (top half -> red)
            var s3:Shape = new Shape();
            s3.x = 64;
            s3.graphics.beginBitmapFill(bmp, null, false, false);
            s3.graphics.drawTriangles(
                Vector.<Number>([0, 0, 32, 0, 32, 32, 0, 32]),
                Vector.<int>([0, 1, 2, 0, 2, 3]),
                Vector.<Number>([0, 0, 1.0, 1, 0, 1.0, 1, 1, 0.25, 0, 1, 0.25])
            );
            s3.graphics.endFill();
            addChild(s3);

            var out3:BitmapData = new BitmapData(32, 32, false, 0x000000);
            out3.draw(s3);
            trace("3_persp_uvt: y20=" + hex(out3.getPixel(4, 20))
                + " y28=" + hex(out3.getPixel(4, 28)));

            // 4. GraphicsTrianglePath via drawGraphicsData with UVT
            var s4:Shape = new Shape();
            s4.x = 96;
            s4.graphics.beginBitmapFill(bmp, null, false, false);
            s4.graphics.drawGraphicsData(Vector.<IGraphicsData>([
                new GraphicsTrianglePath(
                    Vector.<Number>([0, 0, 32, 0, 32, 32, 0, 32]),
                    Vector.<int>([0, 1, 2, 0, 2, 3]),
                    Vector.<Number>([0, 1, 1, 1, 1, 0, 0, 0])
                )
            ]));
            s4.graphics.endFill();
            addChild(s4);

            var out4:BitmapData = new BitmapData(32, 32, false, 0x000000);
            out4.draw(s4);
            trace("4_path_flip_v: TL=" + hex(out4.getPixel(4, 4))
                + " BL=" + hex(out4.getPixel(4, 28)));

            // 5. Bounds and hitTestPoint (checked on enterFrame so stage is attached)
            var b:Rectangle = s1.getBounds(this);
            trace("5_bounds: " + b.x + "," + b.y + "," + b.width + "," + b.height);
            addEventListener(Event.ENTER_FRAME, function onFrame(e:Event):void {
                removeEventListener(Event.ENTER_FRAME, onFrame);
                trace("6_hit: in=" + s1.hitTestPoint(16, 16, true) + " out=" + s1.hitTestPoint(16, 48, true));
            });

            // 7. Validation errors
            checkErr("err_uvt_empty", function():void {
                var s:Shape = new Shape();
                s.graphics.beginBitmapFill(bmp);
                s.graphics.drawTriangles(Vector.<Number>([0, 0, 10, 0, 0, 10]), null, Vector.<Number>([]));
            });
            checkErr("err_uvt_short", function():void {
                var s:Shape = new Shape();
                s.graphics.beginBitmapFill(bmp);
                s.graphics.drawTriangles(Vector.<Number>([0, 0, 10, 0, 0, 10]), null, Vector.<Number>([0, 0, 1, 0]));
            });
            checkErr("err_uvt_bad_len", function():void {
                var s:Shape = new Shape();
                s.graphics.beginBitmapFill(bmp);
                s.graphics.drawTriangles(Vector.<Number>([0, 0, 10, 0, 0, 10]), null, Vector.<Number>([0, 0, 1, 0, 0, 1, 0]));
            });
            checkErr("ok_empty_verts_with_uvt", function():void {
                var s:Shape = new Shape();
                s.graphics.beginBitmapFill(bmp);
                s.graphics.drawTriangles(Vector.<Number>([]), null, Vector.<Number>([0, 0]));
            });
        }

        private function hex(v:uint):String {
            var s:String = v.toString(16).toUpperCase();
            while (s.length < 6) s = "0" + s;
            return s;
        }

        private function checkErr(name:String, fn:Function):void {
            try {
                fn();
                trace(name + ": OK");
            } catch (e:Error) {
                trace(name + ": ERR " + e.errorID);
            }
        }
    }
}
