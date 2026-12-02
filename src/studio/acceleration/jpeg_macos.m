#import <Foundation/Foundation.h>
#import <VideoToolbox/VideoToolbox.h>
#import <CoreVideo/CoreVideo.h>

@interface TrofeoJPEG : NSObject
@property VTCompressionSessionRef session;
@property CVPixelBufferRef pixel;
@property NSData *output;
@property OSStatus error;
@property int64_t frame;
@property double quality;
@end
@implementation TrofeoJPEG
- (void)dealloc {
    if (_session) { VTCompressionSessionInvalidate(_session); CFRelease(_session); }
    if (_pixel) CVPixelBufferRelease(_pixel);
}
@end
static void encoded(void *context, void *source, OSStatus status, VTEncodeInfoFlags flags, CMSampleBufferRef sample) {
    (void)source; (void)flags;
    TrofeoJPEG *encoder = (__bridge TrofeoJPEG *)context;
    encoder.error = status;
    if (status || !sample) { if (!status) encoder.error = -20002; return; }
    CMBlockBufferRef block = CMSampleBufferGetDataBuffer(sample);
    if (!block) { encoder.error = -20003; return; }
    NSMutableData *data = [NSMutableData dataWithLength:CMBlockBufferGetDataLength(block)];
    encoder.error = CMBlockBufferCopyDataBytes(block, 0, data.length, data.mutableBytes);
    if (!encoder.error) encoder.output = data;
}
void *trofeo_jpeg_create(int width, int height, int *error) {
    @autoreleasepool {
        TrofeoJPEG *encoder = [TrofeoJPEG new];
        VTCompressionSessionRef session = NULL;
        *error = VTCompressionSessionCreate(NULL, width, height, kCMVideoCodecType_JPEG,
            (__bridge CFDictionaryRef)@{(__bridge NSString *)kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder:@YES},
            (__bridge CFDictionaryRef)@{(__bridge NSString *)kCVPixelBufferPixelFormatTypeKey:@(kCVPixelFormatType_32BGRA),
                (__bridge NSString *)kCVPixelBufferIOSurfacePropertiesKey:@{}},
            NULL, encoded, (__bridge void *)encoder, &session);
        if (*error) return NULL;
        encoder.session = session;
        VTSessionSetProperty(session, kVTCompressionPropertyKey_RealTime, kCFBooleanTrue);
        // JPEG decoders use the full-range BT.601 matrix. VT otherwise chooses
        // video colorimetry for a wide frame, shifting saturated UI colors.
        *error = VTSessionSetProperty(session, kVTCompressionPropertyKey_PixelTransferProperties,
            (__bridge CFDictionaryRef)@{(__bridge NSString *)kVTPixelTransferPropertyKey_DestinationYCbCrMatrix:
                (__bridge NSString *)kCVImageBufferYCbCrMatrix_ITU_R_601_4});
        if (*error) return NULL;
        CVPixelBufferRef pixel = NULL;
        *error = CVPixelBufferCreate(NULL, width, height, kCVPixelFormatType_32BGRA,
            (__bridge CFDictionaryRef)@{(__bridge NSString *)kCVPixelBufferIOSurfacePropertiesKey:@{}}, &pixel);
        if (*error) return NULL;
        encoder.pixel = pixel;
        CVBufferSetAttachment(pixel, kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_601_4, kCVAttachmentMode_ShouldPropagate);
        encoder.quality = -1;
        return (__bridge_retained void *)encoder;
    }
}
int trofeo_jpeg_encode(void *context, const uint8_t *rgba, double quality, uint8_t *output, size_t capacity, size_t *length) {
    @autoreleasepool {
        TrofeoJPEG *encoder = (__bridge TrofeoJPEG *)context;
        OSStatus error = 0;
        if (encoder.quality != quality) {
            error = VTSessionSetProperty(encoder.session, kVTCompressionPropertyKey_Quality, (__bridge CFNumberRef)@(quality));
            if (error) return error;
            encoder.quality = quality;
        }
        error = CVPixelBufferLockBaseAddress(encoder.pixel, 0);
        if (error) return error;
        uint8_t *pixels = CVPixelBufferGetBaseAddress(encoder.pixel);
        size_t width = CVPixelBufferGetWidth(encoder.pixel), height = CVPixelBufferGetHeight(encoder.pixel);
        size_t stride = CVPixelBufferGetBytesPerRow(encoder.pixel);
        for (size_t y=0; y<height; y++) for (size_t x=0; x<width; x++) {
            const uint8_t *src = rgba+(y*width+x)*4;
            uint8_t *dst = pixels+y*stride+x*4;
            dst[0]=src[2]; dst[1]=src[1]; dst[2]=src[0]; dst[3]=255;
        }
        CVPixelBufferUnlockBaseAddress(encoder.pixel, 0);
        encoder.output = nil; encoder.error = 0;
        error = VTCompressionSessionEncodeFrame(encoder.session, encoder.pixel, CMTimeMake(encoder.frame++, 30), CMTimeMake(1, 30), NULL, NULL, NULL);
        if (error) return error;
        error = VTCompressionSessionCompleteFrames(encoder.session, kCMTimeInvalid);
        if (error) return error;
        if (encoder.error) return encoder.error;
        if (!encoder.output.length) return -20004;
        *length = encoder.output.length;
        if (*length > capacity) return -20001;
        memcpy(output, encoder.output.bytes, *length);
        return 0;
    }
}
void trofeo_jpeg_destroy(void *context) { CFBridgingRelease(context); }
