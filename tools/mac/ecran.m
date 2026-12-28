// Provisoire : branche un écran virtuel pendant quelques secondes (essai de la détection). Usage : ecran secondes
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
@interface CGVirtualDisplayDescriptor : NSObject
@property(retain, nonatomic) dispatch_queue_t queue;
@property(retain, nonatomic) NSString *name;
@property(nonatomic) unsigned int maxPixelsHigh, maxPixelsWide, serialNum, productID, vendorID;
@property(nonatomic) CGSize sizeInMillimeters;
@end
@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned int)w height:(unsigned int)h refreshRate:(double)r;
@end
@interface CGVirtualDisplaySettings : NSObject
@property(retain, nonatomic) NSArray *modes;
@property(nonatomic) unsigned int hiDPI;
@end
@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
@end
int main(int argc, char **argv) {
  @autoreleasepool {
    CGVirtualDisplayDescriptor *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
    d.queue = dispatch_get_global_queue(0, 0); d.name = @"Essai"; d.maxPixelsWide = 2560; d.maxPixelsHigh = 1440; d.sizeInMillimeters = CGSizeMake(597, 336); d.vendorID = 0x10AC; d.productID = 0x419B; d.serialNum = 42;
    CGVirtualDisplay *v = [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
    CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
    s.modes = @[ [[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:2560 height:1440 refreshRate:60], [[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:1920 height:1080 refreshRate:60] ];
    printf("écran virtuel : %s\n", v && [v applySettings:s] ? "branché" : "refusé"); fflush(stdout);
    [NSThread sleepForTimeInterval:atof(argv[1])];
    (void)v;
  }
}
