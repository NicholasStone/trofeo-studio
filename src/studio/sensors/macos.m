// Read-only native sensor bridge. HID API references: fermion-star/apple_sensors,
// freedomtan/sensors (BSD-3-Clause; see studio-assets/licenses/apple-sensors-BSD.txt).
#import <Foundation/Foundation.h>
#import <IOKit/IOKitLib.h>
#import <IOKit/hidsystem/IOHIDEventSystemClient.h>
#include <sys/mount.h>
#include <math.h>
typedef struct __IOHIDEvent *IOHIDEventRef;
typedef struct __IOHIDServiceClient *IOHIDServiceClientRef;
extern IOHIDEventSystemClientRef IOHIDEventSystemClientCreate(CFAllocatorRef);
extern int IOHIDEventSystemClientSetMatching(IOHIDEventSystemClientRef, CFDictionaryRef);
extern IOHIDEventRef IOHIDServiceClientCopyEvent(IOHIDServiceClientRef,int64_t,int32_t,int64_t);
extern CFTypeRef IOHIDServiceClientCopyProperty(IOHIDServiceClientRef,CFStringRef);
extern double IOHIDEventGetFloatValue(IOHIDEventRef,int32_t);
typedef struct {double cpu,gpu,usage,disk;} SensorValues;
SensorValues trofeo_sensors_read(void) {
 @autoreleasepool {
    SensorValues out={NAN,NAN,NAN,NAN};
    struct statfs disk;
    // /System/Volumes/Data is the user data volume on modern APFS macOS.
    if (statfs("/System/Volumes/Data", &disk)==0 && disk.f_blocks>0)
        out.disk=100.0*(disk.f_blocks-disk.f_bavail)/disk.f_blocks;
    static IOHIDEventSystemClientRef client;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        client=IOHIDEventSystemClientCreate(kCFAllocatorDefault);
        if (client) {
            NSDictionary *matching=@{@"PrimaryUsagePage":@0xff00,@"PrimaryUsage":@5};
            IOHIDEventSystemClientSetMatching(client,(__bridge CFDictionaryRef)matching);
        }
    });
    if (client) {
        CFArrayRef services=IOHIDEventSystemClientCopyServices(client);
        if (services) {
            for (CFIndex i=0;i<CFArrayGetCount(services);i++) {
                IOHIDServiceClientRef service=(IOHIDServiceClientRef)CFArrayGetValueAtIndex(services,i);
                IOHIDEventRef event=IOHIDServiceClientCopyEvent(service,15,0,0);
                if (!event) continue;
                double value=IOHIDEventGetFloatValue(event,15<<16); CFRelease(event);
                NSString *name=CFBridgingRelease(IOHIDServiceClientCopyProperty(service,CFSTR("Product")));
                if (![name isKindOfClass:NSString.class] || !isfinite(value) || value<=0 || value>150) continue;
                if ([name containsString:@"CPU"]||[name containsString:@"pACC"]||[name containsString:@"eACC"]||[name containsString:@"PMU tdie"])
                    out.cpu=isnan(out.cpu)?value:fmax(out.cpu,value);
                else if ([name containsString:@"GPU"]||([name hasPrefix:@"PMU TP"]&&[name hasSuffix:@"g"]))
                    out.gpu=isnan(out.gpu)?value:fmax(out.gpu,value);
            }
            CFRelease(services);
        }

    }
    io_iterator_t iterator=0;
    if (IOServiceGetMatchingServices(0,IOServiceMatching("IOAccelerator"),&iterator)==KERN_SUCCESS) {
        io_service_t service;
        while ((service=IOIteratorNext(iterator))) {
            NSDictionary *stats=CFBridgingRelease(IORegistryEntryCreateCFProperty(service,CFSTR("PerformanceStatistics"),kCFAllocatorDefault,0));
            if ([stats isKindOfClass:NSDictionary.class]) {
                NSNumber *usage=stats[@"Device Utilization %"]?:stats[@"GPU Activity(%)"];
                if ([usage isKindOfClass:NSNumber.class]) out.usage=isnan(out.usage)?usage.doubleValue:fmax(out.usage,usage.doubleValue);
                NSNumber *temp=stats[@"Temperature(C)"];
                if (isnan(out.gpu)&&[temp isKindOfClass:NSNumber.class]) out.gpu=temp.doubleValue;
            }
            IOObjectRelease(service);
        }
        IOObjectRelease(iterator);
    }
    return out;
 }
}
